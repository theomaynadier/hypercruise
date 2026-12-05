//! Mise à jour de l'APK : `DownloadManager` télécharge (avec sa propre notification), on interroge son statut chaque
//! seconde (une `NativeActivity` n'a pas de `BroadcastReceiver`), puis on ouvre l'installeur système sur l'URI `content://`.

use android_activity::AndroidApp;
use hc_ui::platform::InstallEvent;
use jni::objects::{JObject, JString, JValue};
use std::mem::ManuallyDrop;
use std::time::{Duration, Instant};

const MIME: &str = "application/vnd.android.package-archive";
const FICHIER: &str = "hypercruise-maj.apk";
// Constantes de `DownloadManager` / `Intent` (évite des lectures de champs statiques).
const STATUT_REUSSI: i32 = 8;
const STATUT_ECHEC: i32 = 16;
const VISIBLE_ET_TERMINE: i32 = 1;
const FLAG_LECTURE_URI: i32 = 0x0000_0001;
const FLAG_NOUVELLE_TACHE: i32 = 0x1000_0000;
const DELAI_MAX: Duration = Duration::from_secs(30 * 60);

fn vm(app: &AndroidApp) -> jni::JavaVM {
    unsafe { jni::JavaVM::from_raw(app.vm_as_ptr() as *mut _) }
}

fn activite<'a>(env: &mut jni::Env<'a>, app: &AndroidApp) -> ManuallyDrop<JObject<'a>> {
    // Référence globale détenue par android-activity : ne pas la libérer.
    ManuallyDrop::new(unsafe { JObject::from_raw(env, app.activity_as_ptr() as jni::sys::jobject) })
}

fn gestionnaire<'a>(env: &mut jni::Env<'a>, app: &AndroidApp) -> jni::errors::Result<JObject<'a>> {
    let activity = activite(env, app);
    let nom = JString::from_str(env, "download")?;
    env.call_method(
        &*activity,
        jni::jni_str!("getSystemService"),
        jni::jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
        &[JValue::Object(&nom)],
    )?
    .l()
}

/// Met le téléchargement en file ; renvoie son identifiant.
fn lancer(app: &AndroidApp, url: &str) -> jni::errors::Result<i64> {
    vm(app).attach_current_thread(|env| -> jni::errors::Result<i64> {
        let activity = activite(env, app);
        let dm = gestionnaire(env, app)?;
        let dossier = JString::from_str(env, "Download")?;
        let nom = JString::from_str(env, FICHIER)?;
        // Supprime l'APK d'une mise à jour précédente (sinon DownloadManager suffixe « -1 »).
        let dir = env
            .call_method(
                &*activity,
                jni::jni_str!("getExternalFilesDir"),
                jni::jni_sig!("(Ljava/lang/String;)Ljava/io/File;"),
                &[JValue::Object(&dossier)],
            )?
            .l()?;
        if !dir.is_null() {
            let ancien = env.new_object(
                jni::jni_str!("java/io/File"),
                jni::jni_sig!("(Ljava/io/File;Ljava/lang/String;)V"),
                &[JValue::Object(&dir), JValue::Object(&nom)],
            )?;
            env.call_method(&ancien, jni::jni_str!("delete"), jni::jni_sig!("()Z"), &[])?;
        }
        let jurl = JString::from_str(env, url)?;
        let uri = env
            .call_static_method(
                jni::jni_str!("android/net/Uri"),
                jni::jni_str!("parse"),
                jni::jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"),
                &[JValue::Object(&jurl)],
            )?
            .l()?;
        let req = env.new_object(
            jni::jni_str!("android/app/DownloadManager$Request"),
            jni::jni_sig!("(Landroid/net/Uri;)V"),
            &[JValue::Object(&uri)],
        )?;
        let mime = JString::from_str(env, MIME)?;
        env.call_method(
            &req,
            jni::jni_str!("setMimeType"),
            jni::jni_sig!("(Ljava/lang/String;)Landroid/app/DownloadManager$Request;"),
            &[JValue::Object(&mime)],
        )?;
        let titre = JString::from_str(env, "Mise à jour d'Hypercruise")?;
        env.call_method(
            &req,
            jni::jni_str!("setTitle"),
            jni::jni_sig!("(Ljava/lang/CharSequence;)Landroid/app/DownloadManager$Request;"),
            &[JValue::Object(&titre)],
        )?;
        env.call_method(
            &req,
            jni::jni_str!("setNotificationVisibility"),
            jni::jni_sig!("(I)Landroid/app/DownloadManager$Request;"),
            &[JValue::Int(VISIBLE_ET_TERMINE)],
        )?;
        env.call_method(
            &req,
            jni::jni_str!("setDestinationInExternalFilesDir"),
            jni::jni_sig!("(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)Landroid/app/DownloadManager$Request;"),
            &[JValue::Object(&activity), JValue::Object(&dossier), JValue::Object(&nom)],
        )?;
        env.call_method(&dm, jni::jni_str!("enqueue"), jni::jni_sig!("(Landroid/app/DownloadManager$Request;)J"), &[JValue::Object(&req)])?
            .j()
    })
}

/// (statut, octets reçus, taille totale ou -1).
fn statut(app: &AndroidApp, id: i64) -> jni::errors::Result<(i32, i64, i64)> {
    vm(app).attach_current_thread(|env| -> jni::errors::Result<(i32, i64, i64)> {
        let dm = gestionnaire(env, app)?;
        let q = env.new_object(jni::jni_str!("android/app/DownloadManager$Query"), jni::jni_sig!("()V"), &[])?;
        let ids = env.new_long_array(1)?;
        ids.set_region(env, 0, &[id])?;
        env.call_method(
            &q,
            jni::jni_str!("setFilterById"),
            jni::jni_sig!("([J)Landroid/app/DownloadManager$Query;"),
            &[JValue::Object(&ids)],
        )?;
        let c = env
            .call_method(
                &dm,
                jni::jni_str!("query"),
                jni::jni_sig!("(Landroid/app/DownloadManager$Query;)Landroid/database/Cursor;"),
                &[JValue::Object(&q)],
            )?
            .l()?;
        if c.is_null() {
            return Ok((STATUT_ECHEC, 0, -1));
        }
        let mut r = (STATUT_ECHEC, 0, -1);
        if env.call_method(&c, jni::jni_str!("moveToFirst"), jni::jni_sig!("()Z"), &[])?.z()? {
            let col = |env: &mut jni::Env, nom: &str| -> jni::errors::Result<i32> {
                let n = JString::from_str(env, nom)?;
                env.call_method(&c, jni::jni_str!("getColumnIndex"), jni::jni_sig!("(Ljava/lang/String;)I"), &[JValue::Object(&n)])?.i()
            };
            let (cs, cr, ct) = (col(env, "status")?, col(env, "bytes_so_far")?, col(env, "total_size")?);
            r.0 = env.call_method(&c, jni::jni_str!("getInt"), jni::jni_sig!("(I)I"), &[JValue::Int(cs)])?.i()?;
            r.1 = env.call_method(&c, jni::jni_str!("getLong"), jni::jni_sig!("(I)J"), &[JValue::Int(cr)])?.j()?;
            r.2 = env.call_method(&c, jni::jni_str!("getLong"), jni::jni_sig!("(I)J"), &[JValue::Int(ct)])?.j()?;
        }
        env.call_method(&c, jni::jni_str!("close"), jni::jni_sig!("()V"), &[])?;
        Ok(r)
    })
}

/// Ouvre l'installeur système sur le fichier téléchargé.
fn ouvrir_installeur(app: &AndroidApp, id: i64) -> jni::errors::Result<bool> {
    vm(app).attach_current_thread(|env| -> jni::errors::Result<bool> {
        let activity = activite(env, app);
        let dm = gestionnaire(env, app)?;
        let uri = env
            .call_method(&dm, jni::jni_str!("getUriForDownloadedFile"), jni::jni_sig!("(J)Landroid/net/Uri;"), &[JValue::Long(id)])?
            .l()?;
        if uri.is_null() {
            return Ok(false);
        }
        let action = JString::from_str(env, "android.intent.action.VIEW")?;
        let intent =
            env.new_object(jni::jni_str!("android/content/Intent"), jni::jni_sig!("(Ljava/lang/String;)V"), &[JValue::Object(&action)])?;
        let mime = JString::from_str(env, MIME)?;
        env.call_method(
            &intent,
            jni::jni_str!("setDataAndType"),
            jni::jni_sig!("(Landroid/net/Uri;Ljava/lang/String;)Landroid/content/Intent;"),
            &[JValue::Object(&uri), JValue::Object(&mime)],
        )?;
        env.call_method(
            &intent,
            jni::jni_str!("addFlags"),
            jni::jni_sig!("(I)Landroid/content/Intent;"),
            &[JValue::Int(FLAG_LECTURE_URI | FLAG_NOUVELLE_TACHE)],
        )?;
        env.call_method(
            &*activity,
            jni::jni_str!("startActivity"),
            jni::jni_sig!("(Landroid/content/Intent;)V"),
            &[JValue::Object(&intent)],
        )?;
        Ok(true)
    })
}

pub fn installer(app: &AndroidApp, url: &str, rappel: &dyn Fn(InstallEvent)) {
    let id = match lancer(app, url) {
        Ok(id) => id,
        Err(e) => {
            log::warn!("mise à jour : DownloadManager : {e}");
            return rappel(InstallEvent::Failed("Téléchargement impossible.".into()));
        }
    };
    let debut = Instant::now();
    loop {
        std::thread::sleep(Duration::from_secs(1));
        match statut(app, id) {
            Ok((STATUT_REUSSI, ..)) => break,
            Ok((STATUT_ECHEC, ..)) => {
                return rappel(InstallEvent::Failed("Le téléchargement a échoué : vérifie la connexion et réessaie.".into()));
            }
            Ok((_, recus, total)) => rappel(InstallEvent::Progress(recus.max(0) as u64, (total > 0).then_some(total as u64))),
            Err(e) => {
                log::warn!("mise à jour : statut : {e}");
                return rappel(InstallEvent::Failed("Suivi du téléchargement impossible.".into()));
            }
        }
        if debut.elapsed() > DELAI_MAX {
            return rappel(InstallEvent::Failed("Téléchargement trop long : réessaie plus tard.".into()));
        }
    }
    match ouvrir_installeur(app, id) {
        Ok(true) => rappel(InstallEvent::Launched),
        Ok(false) => rappel(InstallEvent::Failed("Fichier téléchargé introuvable.".into())),
        Err(e) => {
            log::warn!("mise à jour : installeur : {e}");
            rappel(InstallEvent::Failed("Impossible d'ouvrir l'installeur Android.".into()));
        }
    }
}
