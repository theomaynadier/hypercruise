//! Hypercruise bureau : l'interface partagée dans une fenêtre eframe.

// Allocateur mimalloc : le moteur fait des millions de petites allocations (≈ −5 % de temps en un fil, plus en parallèle).
#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod audio;
mod gps;

struct Shell(hc_ui::App, bool, u32, f64, std::time::Instant);

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut eframe::egui::Ui, _frame: &mut eframe::Frame) {
        let t = std::time::Instant::now();
        self.0.ui(ui);
        if self.1 {
            self.2 += 1;
            self.3 += t.elapsed().as_secs_f64();
            if self.4.elapsed().as_secs() >= 2 {
                eprintln!("[perf] {} images en 2 s, {:.2} ms de ui() par image", self.2, self.3 / f64::from(self.2) * 1000.0);
                (self.2, self.3, self.4) = (0, 0.0, std::time::Instant::now());
            }
        }
    }
}

/// Installe l'audio et la position : rejeu GPX d'essai, sinon `gpsd` s'il répond, sinon démo simulée.
fn install_platform() {
    hc_ui::platform::set_audio(Box::new(audio::Rodio::new()));
    if let Ok(path) = std::env::var("HC_GPS_GPX") {
        let kmh = std::env::var("HC_GPS_SPEED").ok().and_then(|v| v.parse().ok()).unwrap_or(60.0);
        if let Some(r) = gps::Replay::from_gpx(&path, kmh) {
            hc_ui::platform::set_location(Box::new(r));
            return;
        }
    }
    if gps::gpsd_present() {
        hc_ui::platform::set_location(Box::new(gps::Gpsd::new()));
    }
}

fn main() -> eframe::Result {
    install_platform();
    eframe::run_native(
        "Hypercruise",
        eframe::NativeOptions {
            viewport: eframe::egui::ViewportBuilder::default()
                .with_title("Hypercruise")
                .with_app_id("hypercruise")
                .with_inner_size([1280.0, 800.0])
                .with_min_inner_size([640.0, 480.0]),
            ..Default::default()
        },
        Box::new(|cc| {
            Ok(Box::new(Shell(hc_ui::App::new(&cc.egui_ctx), std::env::var_os("HC_PERF").is_some(), 0, 0.0, std::time::Instant::now())))
        }),
    )
}
