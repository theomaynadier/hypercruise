//! Capteurs et sortie audio fournis par la plateforme : l'application (bureau, Android) les installe
//! au démarrage, le guidage les interroge. Sans source de position, le guidage reste en démo simulée.

use hc_core::nav::Fix;
use include_dir::{Dir, include_dir};
use std::sync::{Mutex, OnceLock};

/// Clips vocaux préenregistrés (`app/assets/voice/fr/<id>.ogg`), embarqués dans le binaire.
static CLIPS: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../../app/assets/voice/fr");

/// Octets OGG du clip `id` (identifiant validé par `hc_core::voice::valid`).
pub fn clip(id: &str) -> Option<&'static [u8]> {
    if !hc_core::voice::valid(id) {
        return None;
    }
    CLIPS.get_file(format!("{id}.ogg")).map(|f| f.contents())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpsState {
    /// Permission refusée ou GPS coupé : le message explique quoi faire.
    Unavailable,
    /// En attente d'un premier point.
    Searching,
    Active,
}

/// Source de positions réelles.
pub trait LocationSource: Send + Sync {
    /// Demande l'autorisation et démarre les mises à jour (idempotent).
    fn start(&self);
    fn stop(&self);
    /// Début ou fin d'un vrai guidage (Android : service de premier plan).
    fn guidance(&self, _on: bool) {}
    /// Dernier point reçu, une seule fois (`None` s'il n'y en a pas de nouveau).
    fn take_fix(&self) -> Option<Fix>;
    fn state(&self) -> GpsState;
    /// Explication affichable quand `state() == Unavailable`.
    fn message(&self) -> String {
        String::new()
    }
}

/// Lecteur des clips vocaux.
pub trait AudioSink: Send + Sync {
    /// Joue `ogg` (le clip `id`) en remplaçant l'annonce en cours. `false` si la lecture est impossible.
    fn play(&self, id: &str, ogg: &'static [u8]) -> bool;
    fn stop(&self);
}

/// Avancement d'une installation déléguée à l'hôte (Android : `DownloadManager` puis installeur système).
#[derive(Clone, Debug, PartialEq)]
pub enum InstallEvent {
    Progress(u64, Option<u64>),
    /// L'installeur système est ouvert : la suite se passe hors de l'appli.
    Launched,
    Failed(String),
}

pub type InstallCallback = Box<dyn Fn(InstallEvent) + Send>;
type Installer = Box<dyn Fn(String, InstallCallback) + Send + Sync>;
static INSTALLER: OnceLock<Installer> = OnceLock::new();

/// L'hôte installe lui-même le paquet à l'adresse donnée et rend compte par le rappel.
pub fn set_installer(f: impl Fn(String, InstallCallback) + Send + Sync + 'static) {
    let _ = INSTALLER.set(Box::new(f));
}

type Keyboard = Box<dyn Fn(bool) + Send + Sync>;
static KEYBOARD: OnceLock<Keyboard> = OnceLock::new();

/// L'hôte affiche ou masque le clavier virtuel (Android) quand un champ de texte prend ou perd le focus.
pub fn set_keyboard(f: impl Fn(bool) + Send + Sync + 'static) {
    let _ = KEYBOARD.set(Box::new(f));
}

pub fn keyboard(show: bool) {
    if let Some(f) = KEYBOARD.get() {
        f(show);
    }
}

pub fn installer() -> Option<&'static Installer> {
    INSTALLER.get()
}

static LOCATION: OnceLock<Box<dyn LocationSource>> = OnceLock::new();
static AUDIO: OnceLock<Box<dyn AudioSink>> = OnceLock::new();
static VOICE_ERROR: Mutex<bool> = Mutex::new(false);

pub fn set_location(s: Box<dyn LocationSource>) {
    let _ = LOCATION.set(s);
}

pub fn set_audio(s: Box<dyn AudioSink>) {
    let _ = AUDIO.set(s);
}

pub fn location() -> Option<&'static dyn LocationSource> {
    LOCATION.get().map(|b| b.as_ref())
}

/// Joue un clip ; `false` (et erreur mémorisée pour l'interface) si impossible.
pub fn play(id: &str) -> bool {
    let ok = match (AUDIO.get(), clip(id)) {
        (Some(a), Some(ogg)) => a.play(id, ogg),
        _ => false,
    };
    if !ok {
        *VOICE_ERROR.lock().unwrap() = true;
    }
    ok
}

pub fn stop_audio() {
    if let Some(a) = AUDIO.get() {
        a.stop();
    }
}

/// Vrai une seule fois après un échec de lecture (pour prévenir l'utilisateur, le visuel continue).
pub fn take_voice_error() -> bool {
    std::mem::take(&mut *VOICE_ERROR.lock().unwrap())
}
