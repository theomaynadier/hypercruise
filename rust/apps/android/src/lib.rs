//! Point d'entrée Android : `NativeActivity` → `android_main` → eframe.
#![cfg(target_os = "android")]

mod bridge;

use android_activity::AndroidApp;

// Allocateur mimalloc : bien plus rapide que scudo (Android) pour les millions de petites allocations du moteur.
#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("hypercruise"));
    // `panic = "abort"` en release : sans ce hook, la cause du crash serait perdue.
    std::panic::set_hook(Box::new(|info| log::error!("panic: {info}")));

    // Dossiers : `HOME` sert au cache des tuiles (`dirs`), `HC_SEGMENTS` aux tuiles de routage .rd5
    // (dossier « externe » de l'app, atteignable par `adb push` : …/Android/data/fr.hypercruise.rs/files/segments).
    if let Some(dir) = app.internal_data_path() {
        // SAFETY: appelé au tout début, avant tout autre fil.
        unsafe { std::env::set_var("HOME", &dir) };
    }
    if std::env::var_os("HC_SEGMENTS").is_none() {
        if let Some(ext) = app.external_data_path() {
            unsafe { std::env::set_var("HC_SEGMENTS", ext.join("segments")) };
        }
    }

    hc_ui::platform::set_location(Box::new(bridge::AndroidLocation::new(app.clone())));
    hc_ui::platform::set_audio(Box::new(bridge::AndroidAudio::new(app.clone())));

    let options = eframe::NativeOptions { android_app: Some(app), ..Default::default() };
    if let Err(e) = eframe::run_native("Hypercruise", options, Box::new(|cc| Ok(Box::new(Shell(hc_ui::App::new(&cc.egui_ctx)))))) {
        log::error!("eframe: {e}");
    }
}

struct Shell(hc_ui::App);

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut eframe::egui::Ui, _frame: &mut eframe::Frame) {
        self.0.ui(ui);
    }
}
