//! Point d'entrée Android : `NativeActivity` → `android_main` → eframe.
#![cfg(target_os = "android")]

mod bridge;
mod maj;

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

    // Version installée simulée pour essayer la mise à jour : `setprop debug.hc.update_from 0.1.0-alpha.1`.
    if let Ok(o) = std::process::Command::new("getprop").arg("debug.hc.update_from").output() {
        let v = String::from_utf8_lossy(&o.stdout).trim().to_string();
        if !v.is_empty() {
            // SAFETY: appelé au tout début, avant tout autre fil.
            unsafe { std::env::set_var("HC_UPDATE_FROM", v) };
        }
    }
    // Mise à jour intégrée : téléchargement par `DownloadManager`, puis installeur système.
    let installer_app = app.clone();
    hc_ui::platform::set_installer(move |url, callback| {
        let a = installer_app.clone();
        std::thread::spawn(move || maj::installer(&a, &url, &*callback));
    });
    hc_ui::platform::set_location(Box::new(bridge::AndroidLocation::new(app.clone())));
    hc_ui::platform::set_audio(Box::new(bridge::AndroidAudio::new(app.clone())));

    let kb_app = app.clone();
    hc_ui::platform::set_keyboard(move |show| {
        if show {
            kb_app.show_soft_input(true);
        } else {
            kb_app.hide_soft_input(true);
        }
    });
    let insets_app = app.clone();
    let options = eframe::NativeOptions { android_app: Some(app), ..Default::default() };
    if let Err(e) = eframe::run_native(
        "Hypercruise",
        options,
        Box::new(move |cc| Ok(Box::new(Shell { app: hc_ui::App::new(&cc.egui_ctx), android: insets_app }))),
    ) {
        log::error!("eframe: {e}");
    }
}

struct Shell {
    app: hc_ui::App,
    android: AndroidApp,
}

impl eframe::App for Shell {
    /// Injecte les marges système : `content_rect()` d'egui les exclut ensuite (la carte ne passe plus sous les barres).
    fn raw_input_hook(&mut self, ctx: &eframe::egui::Context, raw: &mut eframe::egui::RawInput) {
        if let Some([top, right, bottom, left]) = bridge::system_insets(&self.android) {
            let k = ctx.pixels_per_point().max(0.5);
            raw.safe_area_insets = Some(eframe::egui::SafeAreaInsets(eframe::egui::epaint::MarginF32 {
                left: left / k,
                right: right / k,
                top: top / k,
                bottom: bottom / k,
            }));
        }
    }

    fn ui(&mut self, ui: &mut eframe::egui::Ui, _frame: &mut eframe::Frame) {
        self.app.ui(ui);
    }
}
