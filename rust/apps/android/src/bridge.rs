//! Position GPS et annonces vocales Android : appels JNI vers `fr.hypercruise.rs.Bridge` (java/…/Bridge.java).

use android_activity::AndroidApp;
use hc_core::nav::Fix;
use hc_ui::platform::{AudioSink, GpsState, LocationSource};
use jni::objects::{JClass, JDoubleArray, JObject, JString, JValue};
use std::mem::ManuallyDrop;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

/// Exécute `f` sur un fil attaché à la JVM, avec l'activité et la classe `Bridge`.
fn with_bridge<R>(app: &AndroidApp, f: impl FnOnce(&mut jni::Env, &JObject, &JClass) -> jni::errors::Result<R>) -> Option<R> {
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr() as *mut _) };
    let r = vm.attach_current_thread(|env| -> jni::errors::Result<R> {
        // `activity_as_ptr` est une référence globale : ne pas la libérer en fin de portée.
        let activity = ManuallyDrop::new(unsafe { JObject::from_raw(env, app.activity_as_ptr() as jni::sys::jobject) });
        // Le fil natif n'a pas le chargeur de classes de l'appli : on passe par celui de l'activité.
        let loader = env.call_method(&*activity, jni::jni_str!("getClassLoader"), jni::jni_sig!("()Ljava/lang/ClassLoader;"), &[])?.l()?;
        let name = env.new_string("fr.hypercruise.rs.Bridge")?;
        let class = env
            .call_method(
                &loader,
                jni::jni_str!("loadClass"),
                jni::jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"),
                &[JValue::Object(&name)],
            )?
            .l()?;
        let class = unsafe { JClass::from_raw(env, class.into_raw()) };
        f(env, &activity, &class)
    });
    match r {
        Ok(v) => Some(v),
        Err(e) => {
            log::warn!("JNI : {e}");
            None
        }
    }
}

pub struct AndroidLocation {
    app: AndroidApp,
    state: AtomicU8,
    last_try: Mutex<Option<Instant>>,
}

impl AndroidLocation {
    pub fn new(app: AndroidApp) -> Self {
        Self { app, state: AtomicU8::new(GpsState::Searching as u8), last_try: Mutex::new(None) }
    }

    fn set(&self, s: GpsState) {
        self.state.store(s as u8, Ordering::Relaxed);
    }

    fn try_start(&self) {
        *self.last_try.lock().unwrap() = Some(Instant::now());
        let ok = with_bridge(&self.app, |env, act, class| {
            let r = env
                .call_static_method(class, jni::jni_str!("start"), jni::jni_sig!("(Landroid/app/Activity;)I"), &[JValue::Object(act)])?
                .i()?;
            env.call_static_method(class, jni::jni_str!("keepAwake"), jni::jni_sig!("(Z)V"), &[JValue::Bool(true)])?;
            Ok(r)
        });
        match ok {
            Some(1) if self.state.load(Ordering::Relaxed) != GpsState::Active as u8 => self.set(GpsState::Searching),
            Some(1) => {}
            _ => self.set(GpsState::Unavailable),
        }
    }
}

impl LocationSource for AndroidLocation {
    fn start(&self) {
        self.set(GpsState::Searching);
        self.try_start();
    }

    fn stop(&self) {
        with_bridge(&self.app, |env, _, class| {
            env.call_static_method(class, jni::jni_str!("stop"), jni::jni_sig!("()V"), &[])?;
            env.call_static_method(class, jni::jni_str!("keepAwake"), jni::jni_sig!("(Z)V"), &[JValue::Bool(false)])?;
            Ok(())
        });
    }

    fn guidance(&self, on: bool) {
        with_bridge(&self.app, |env, act, class| {
            env.call_static_method(
                class,
                jni::jni_str!("guidance"),
                jni::jni_sig!("(Landroid/app/Activity;Z)V"),
                &[JValue::Object(act), JValue::Bool(on)],
            )?;
            Ok(())
        });
    }

    fn take_fix(&self) -> Option<Fix> {
        // Permission accordée après coup, GPS activé en cours de route : on réessaie toutes les 2 s.
        if self.state.load(Ordering::Relaxed) == GpsState::Unavailable as u8
            && self.last_try.lock().unwrap().is_none_or(|t| t.elapsed() > Duration::from_secs(2))
        {
            self.try_start();
        }
        let v = with_bridge(&self.app, |env, _, class| {
            let obj = env.call_static_method(class, jni::jni_str!("take"), jni::jni_sig!("()[D"), &[])?.l()?;
            if obj.is_null() {
                return Ok(None);
            }
            let arr = unsafe { JDoubleArray::from_raw(env, obj.into_raw()) };
            let mut buf = [0.0f64; 6];
            arr.get_region(env, 0, &mut buf)?;
            Ok(Some(buf))
        })??;
        self.set(GpsState::Active);
        Some(Fix { lat: v[0], lon: v[1], accuracy: v[2], speed: v[3], bearing: Some(v[4]).filter(|b| b.is_finite()), time_ms: v[5] })
    }

    fn state(&self) -> GpsState {
        match self.state.load(Ordering::Relaxed) {
            x if x == GpsState::Unavailable as u8 => GpsState::Unavailable,
            x if x == GpsState::Active as u8 => GpsState::Active,
            _ => GpsState::Searching,
        }
    }

    fn message(&self) -> String {
        with_bridge(&self.app, |env, _, class| {
            let s = env.call_static_method(class, jni::jni_str!("message"), jni::jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
            let s = unsafe { JString::from_raw(env, s.into_raw()) };
            Ok(s.try_to_string(env)?)
        })
        .unwrap_or_default()
    }
}

pub struct AndroidAudio {
    app: AndroidApp,
}

impl AndroidAudio {
    pub fn new(app: AndroidApp) -> Self {
        Self { app }
    }
}

impl AudioSink for AndroidAudio {
    fn play(&self, id: &str, ogg: &'static [u8]) -> bool {
        // MediaPlayer lit un fichier : on dépose le clip dans le dossier interne (une fois).
        let dir = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("voice");
        let path = dir.join(format!("{id}.ogg"));
        if !path.exists() && (std::fs::create_dir_all(&dir).is_err() || std::fs::write(&path, ogg).is_err()) {
            return false;
        }
        // `prepare()` est synchrone : hors du fil d'interface.
        let app = self.app.clone();
        std::thread::spawn(move || {
            with_bridge(&app, |env, _, class| {
                let p = env.new_string(path.to_string_lossy())?;
                env.call_static_method(class, jni::jni_str!("play"), jni::jni_sig!("(Ljava/lang/String;)Z"), &[JValue::Object(&p)])?;
                Ok(())
            });
        });
        true
    }

    fn stop(&self) {
        with_bridge(&self.app, |env, _, class| {
            env.call_static_method(class, jni::jni_str!("stopAudio"), jni::jni_sig!("()V"), &[])?;
            Ok(())
        });
    }
}

/// Marges système (barre d'état, encoche, navigation, clavier) en pixels physiques `[haut, droite, bas, gauche]`,
/// lues par `decorView.getRootWindowInsets()`.
pub fn system_insets(app: &AndroidApp) -> Option<[f32; 4]> {
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr() as *mut _) };
    vm.attach_current_thread(|env| -> jni::errors::Result<Option<[f32; 4]>> {
        let activity = ManuallyDrop::new(unsafe { JObject::from_raw(env, app.activity_as_ptr() as jni::sys::jobject) });
        let window = env.call_method(&*activity, jni::jni_str!("getWindow"), jni::jni_sig!("()Landroid/view/Window;"), &[])?.l()?;
        let decor = env.call_method(&window, jni::jni_str!("getDecorView"), jni::jni_sig!("()Landroid/view/View;"), &[])?.l()?;
        let insets =
            env.call_method(&decor, jni::jni_str!("getRootWindowInsets"), jni::jni_sig!("()Landroid/view/WindowInsets;"), &[])?.l()?;
        if insets.is_null() {
            return Ok(None);
        }
        let mut v = [0.0f32; 4];
        for (i, name) in [
            jni::jni_str!("getSystemWindowInsetTop"),
            jni::jni_str!("getSystemWindowInsetRight"),
            jni::jni_str!("getSystemWindowInsetBottom"),
            jni::jni_str!("getSystemWindowInsetLeft"),
        ]
        .into_iter()
        .enumerate()
        {
            v[i] = env.call_method(&insets, name, jni::jni_sig!("()I"), &[])?.i()? as f32;
        }
        Ok(Some(v))
    })
    .ok()
    .flatten()
}
