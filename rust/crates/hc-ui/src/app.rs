//! Écran principal : planification (lieux, options), choix d'itinéraire (cartes Éco / Compromis /
//! Rapide) et carte. Même organisation que l'application d'origine : cartes flottantes sur la carte.

use crate::engine::{Backend, EngineNative, segments_dir};
use crate::icons;
use crate::navigation::{Intent, NavSession};
use crate::places::{self, Place};
use crate::platform;
use crate::store::{self, Appearance, Store};
use crate::theme::{self, *};
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, Vec2};
use hc_core::costs::{CostBreakdown, cost_breakdown};
use hc_core::planner::{PlanError, PlanResult, Planner};
use hc_core::profile::Profile;
use hc_core::route::Route;
use hc_map::{LatLon, MapView, Overlay};
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

mod screens;

const PANEL_W: f32 = 420.0;

enum Msg {
    Progress(String),
    Snapshot(Box<PlanResult>),
    Done(Box<Result<PlanResult, PlanError>>),
}

struct Job {
    rx: Receiver<Msg>,
    progress: String,
    cancel: Arc<AtomicBool>,
    started: Instant,
}

#[derive(Default)]
struct Endpoint {
    text: String,
    place: Option<Place>,
    suggestions: Vec<Place>,
    last_query: String,
    edited: Option<Instant>,
    rx: Option<Receiver<Result<Vec<Place>, String>>>,
}

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Eco,
    Compromise,
    Fast,
    Variant,
}

struct Item {
    role: Role,
    title: String,
    sub: String,
    color: Color32,
    route: Route,
    cost: CostBreakdown,
    points: Vec<LatLon>,
    option: bool,
    /// Bouchons (`true`) et ralentissements (`false`) mesurés le long du trajet, pour l'affichage.
    jams: Vec<(Vec<LatLon>, bool)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Home,
    Plan,
    Choice,
    Menu,
    Settings,
    Bilan,
    History,
    Detail,
}

fn hex(s: &str, default: Color32) -> Color32 {
    let s = s.trim_start_matches('#');
    if s.len() != 6 {
        return default;
    }
    let v = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).unwrap_or(0);
    Color32::from_rgb(v(0), v(2), v(4))
}

pub fn duration(seconds: f64) -> String {
    let m = (seconds.abs() / 60.0).round() as i64;
    if m >= 60 { format!("{} h {:02}", m / 60, m % 60) } else { format!("{m} min") }
}

pub fn euros(v: f64) -> String {
    let v = if v.abs() < 0.005 { 0.0 } else { v };
    format!("{v:.2} €").replace('.', ",")
}

pub struct App {
    map: MapView,
    backend: Arc<Mutex<Backend>>,
    profile: Profile,
    from: Endpoint,
    to: Endpoint,
    job: Option<Job>,
    items: Vec<Item>,
    selected: usize,
    errors: Vec<String>,
    error: Option<String>,
    map_pick: Option<LatLon>,
    fit_pending: bool,
    screen: Screen,
    fast_seconds: f64,
    fast_total: Option<f64>,
    mascot: Option<TextureHandle>,
    auto: Option<(String, String)>,
    nav: Option<NavSession>,
    auto_nav: bool,
    panel_w: f32,
    others_open: bool,
    /// Vrai tant que le plan affiche un résultat intermédiaire (la recherche continue).
    refining: bool,
    store: Store,
    /// Historique : trajets terminés (vrai) ou destinations (faux).
    trips_view: bool,
    about_open: bool,
    export_msg: Option<String>,
    maps_job: Option<crate::maps::Job>,
    /// Arrêt dur du moteur (le bouton Annuler coupe aussi les recherches en cours).
    abort: hc_brouter::router::local::AbortHandle,
    /// Recherche de mise à jour en cours (résultat reçu par le canal) et dernier résultat.
    update_rx: Option<Receiver<crate::update::Outcome>>,
    update_outcome: Option<crate::update::Outcome>,
    /// Bilan : nombre de mois en arrière affichés (0 = ce mois-ci).
    bilan_back: u32,
    /// « Ma position » demandée : on attend le premier point GPS.
    locating: Option<Instant>,
    locate_msg: Option<String>,
    maps_msg: Option<Result<String, String>>,
}

impl App {
    pub fn new(ctx: &egui::Context) -> Self {
        theme::apply(ctx);
        let img = egui::ColorImage::from_rgba_unmultiplied([160, 160], include_bytes!("../assets/mascot160.rgba"));
        let mascot = Some(ctx.load_texture("mascot", img, egui::TextureOptions::LINEAR));
        let native = EngineNative::new(segments_dir());
        let abort = native.abort_handle();
        let backend = Backend { native, planner: Planner { parallel: crate::engine::default_parallelism(), ..Planner::default() } };
        let store = Store::load();
        let restored = (std::env::var_os("HC_SCREEN").is_none() && std::env::var_os("HC_AUTOPLAN").is_none())
            .then(|| store.last_plan.clone())
            .flatten();
        let endpoint = |s: &store::Saved| Endpoint {
            text: s.label.clone(),
            last_query: s.label.clone(),
            place: Some(Place { label: s.label.clone(), lat: s.lat, lon: s.lon }),
            ..Endpoint::default()
        };
        let auto = std::env::var("HC_AUTOPLAN").ok().and_then(|v| v.split_once('|').map(|(a, b)| (a.to_string(), b.to_string())));
        Self {
            map: MapView::new(ctx.clone()),
            backend: Arc::new(Mutex::new(backend)),
            profile: store.profile.clone(),
            from: restored.as_ref().map_or_else(Endpoint::default, |r| endpoint(&r.0)),
            to: restored.as_ref().map_or_else(Endpoint::default, |r| endpoint(&r.1)),
            job: None,
            items: Vec::new(),
            selected: 0,
            errors: Vec::new(),
            error: None,
            map_pick: None,
            fit_pending: false,
            screen: match std::env::var("HC_SCREEN").as_deref() {
                Ok("menu") => Screen::Menu,
                Ok("settings") => Screen::Settings,
                Ok("bilan") => Screen::Bilan,
                Ok("trips") | Ok("history") => Screen::History,
                _ if auto.is_some() || restored.is_some() => Screen::Plan,
                _ => Screen::Home,
            },
            fast_seconds: 0.0,
            fast_total: None,
            mascot,
            nav: None,
            auto_nav: std::env::var("HC_AUTONAV").is_ok(),
            auto,
            panel_w: PANEL_W,
            others_open: false,
            refining: false,
            store,
            trips_view: std::env::var("HC_SCREEN").is_ok_and(|v| v == "trips"),
            about_open: false,
            export_msg: None,
            maps_job: None,
            abort,
            update_rx: None,
            update_outcome: None,
            bilan_back: 0,
            locating: None,
            locate_msg: None,
            maps_msg: None,
        }
    }

    fn start(&mut self, ctx: &egui::Context) {
        let (Some(a), Some(b)) = (self.from.place.clone(), self.to.place.clone()) else {
            self.error = Some("Choisis un départ et une arrivée dans les suggestions.".into());
            return;
        };
        self.error = None;
        self.store.remember_destination(&b.label, b.lat, b.lon);
        let saved = |p: &Place| store::Saved { label: p.label.clone(), lat: p.lat, lon: p.lon, at: String::new() };
        self.store.last_plan = Some((saved(&a), saved(&b)));
        self.store.save();
        let (tx, rx): (Sender<Msg>, Receiver<Msg>) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        self.job = Some(Job { rx, progress: "Démarrage…".into(), cancel: cancel.clone(), started: Instant::now() });
        let (backend, profile, ctx) = (self.backend.clone(), self.profile.clone(), ctx.clone());
        crate::traffic::shared().lock().unwrap().configure(&self.store.tomtom_key, self.store.traffic_routing);
        std::thread::spawn(move || {
            let from = json!({ "lat": a.lat, "lon": a.lon, "label": a.label });
            let to = json!({ "lat": b.lat, "lon": b.lon, "label": b.label });
            let mut guard = backend.lock().unwrap();
            let Backend { native, planner } = &mut *guard;
            let (ptx, pctx) = (tx.clone(), ctx.clone());
            let mut progress = move |s: &str| {
                let _ = ptx.send(Msg::Progress(s.to_string()));
                pctx.request_repaint();
            };
            planner.anytime = true;
            let (stx, sctx) = (tx.clone(), ctx.clone());
            planner.on_snapshot = Some(Box::new(move |r| {
                let _ = stx.send(Msg::Snapshot(Box::new(r)));
                sctx.request_repaint();
            }));
            let mut traffic = crate::traffic::shared().lock().unwrap();
            let traffic: Option<&mut dyn hc_core::planner::Traffic> =
                if hc_core::planner::Traffic::enabled(&*traffic) { Some(&mut *traffic) } else { None };
            let res = planner.plan(native, traffic, &from, &to, &profile, None, cancel, &mut progress, None);
            let _ = tx.send(Msg::Done(Box::new(res)));
            ctx.request_repaint();
        });
    }

    fn poll(&mut self, ctx: &egui::Context) {
        if let (Some(since), Some(loc)) = (self.locating, platform::location()) {
            if let Some(fix) = loc.take_fix() {
                let label = "Ma position".to_string();
                self.from =
                    Endpoint { text: label.clone(), place: Some(Place { label, lat: fix.lat, lon: fix.lon }), ..Endpoint::default() };
                self.locating = None;
                self.locate_msg = None;
                loc.stop();
            } else if loc.state() == platform::GpsState::Unavailable {
                self.locate_msg = Some(loc.message());
                self.locating = None;
            } else if since.elapsed() > Duration::from_secs(30) {
                self.locate_msg = Some("Position introuvable : vérifie le GPS puis réessaie.".into());
                self.locating = None;
                loc.stop();
            } else {
                ctx.request_repaint_after(Duration::from_millis(250));
            }
        }
        if let Some((a, b)) = self.auto.clone() {
            for (e, text) in [(&mut self.from, a), (&mut self.to, b)] {
                if e.place.is_none() && e.text.is_empty() {
                    e.text = text;
                    e.edited = Some(Instant::now() - Duration::from_secs(1));
                } else if e.place.is_none()
                    && let Some(s) = e.suggestions.first().cloned()
                {
                    e.text = s.label.clone();
                    e.last_query = s.label.clone();
                    e.place = Some(s);
                    e.suggestions.clear();
                }
            }
            if self.from.place.is_some() && self.to.place.is_some() {
                self.auto = None;
                self.start(ctx);
            }
        }
        if let Some(job) = &mut self.job {
            let mut done = None;
            let mut snap = None;
            while let Ok(m) = job.rx.try_recv() {
                match m {
                    Msg::Progress(s) => job.progress = s,
                    Msg::Snapshot(r) => snap = Some(r),
                    Msg::Done(r) => done = Some(r),
                }
            }
            if let Some(r) = snap
                && done.is_none()
            {
                self.show(*r, true);
            }
            if let Some(r) = done {
                self.job = None;
                match *r {
                    Ok(res) => {
                        self.show(res, false);
                        if std::env::var_os("HC_AUTOEXPORT").is_some() {
                            let _ = self.export_gpx(self.selected).map(|p| eprintln!("[export] {}", p.display()));
                        }
                        let want_eco = std::env::var("HC_AUTONAV").is_ok_and(|v| v == "eco");
                        let eco = self.items.iter().position(|i| i.role == Role::Eco);
                        if self.auto_nav && (!want_eco || eco.is_some()) {
                            self.auto_nav = false;
                            if want_eco && let Some(i) = eco {
                                self.selected = i;
                            }
                            self.start_nav_with(!std::env::var("HC_AUTONAV").is_ok_and(|v| v == "gps"));
                        } else if std::env::var_os("HC_AUTODETAIL").is_some() {
                            self.screen = Screen::Detail;
                        }
                    }
                    Err(e) if e.cancelled => {}
                    Err(e) => self.error = Some(e.message),
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
        for e in [&mut self.from, &mut self.to] {
            if let Some(rx) = &e.rx
                && let Ok(r) = rx.try_recv()
            {
                e.rx = None;
                e.suggestions = r.unwrap_or_default();
            }
            if let Some(t) = e.edited {
                if t.elapsed() > Duration::from_millis(450) && e.text.trim().len() >= 3 && e.text != e.last_query && e.rx.is_none() {
                    e.edited = None;
                    e.last_query = e.text.clone();
                    let (tx, rx) = channel();
                    e.rx = Some(rx);
                    let (q, c) = (e.text.clone(), ctx.clone());
                    std::thread::spawn(move || {
                        let _ = tx.send(places::search(&q));
                        c.request_repaint();
                    });
                } else {
                    ctx.request_repaint_after(Duration::from_millis(200));
                }
            }
        }
    }

    fn show(&mut self, res: PlanResult, partial: bool) {
        if std::env::var_os("HC_PERF").is_some() && partial {
            let roles: Vec<&str> = res.routes.iter().map(|r| r.selection_role.as_str()).collect();
            eprintln!("[snapshot] {:.1} s : {}", res.elapsed_ms / 1000.0, roles.join("+"));
        }
        if std::env::var_os("HC_PERF").is_some() && !partial {
            eprintln!("[plan] {:.1} s, {} candidats, {} requêtes moteur", res.elapsed_ms / 1000.0, res.candidates, res.jobs.len());
            for r in &res.routes {
                let c = cost_breakdown(&r.route, &self.profile);
                eprintln!(
                    "[plan] carte {:<10} {:>6.0} s {:>6.1} km coût {:?} €",
                    r.selection_role,
                    r.route.seconds,
                    r.route.km,
                    c.total_euros.map(|x| (x * 100.0).round() / 100.0)
                );
            }
            for j in &res.jobs {
                eprintln!("[plan]   {:<26} {:<7} {:>7.0} ms", j.tag, j.op, j.ms);
            }
        }
        let p = &self.profile;
        self.fast_total = res.routes.iter().find(|r| r.is_baseline).and_then(|r| cost_breakdown(&r.route, p).total_euros);
        self.fast_seconds = res.routes.iter().find(|r| r.is_baseline).map_or(0.0, |r| r.route.seconds);
        let mut items = Vec::new();
        for r in &res.routes {
            let (role, color) = match r.selection_role.as_str() {
                "economy" => (Role::Eco, ECO),
                "fast" => (Role::Fast, FAST),
                "variant" => (Role::Variant, GRAY_ROUTE),
                _ => (Role::Compromise, COMP),
            };
            let _ = hex(r.color, color);
            items.push(Item {
                role,
                title: r.route.label.clone(),
                sub: traffic_sub(&r.route),
                color,
                points: r.route.coordinates().to_vec(),
                cost: cost_breakdown(&r.route, p),
                route: r.route.clone(),
                option: false,
                jams: jam_lines(&r.route),
            });
        }
        for o in &res.compromise_options {
            if res.routes.iter().any(|r| r.route.coordinates() == o.route.coordinates()) {
                continue;
            }
            items.push(Item {
                role: Role::Compromise,
                title: o.choice.label.clone(),
                sub: [
                    o.choice.actual_toll_ratio.map(|x| format!("{:.0} % des péages du Rapide", x * 100.0)).unwrap_or_default(),
                    traffic_sub(&o.route),
                ]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" · "),
                color: COMP,
                points: o.route.coordinates().to_vec(),
                cost: cost_breakdown(&o.route, p),
                route: o.route.clone(),
                option: true,
                jams: jam_lines(&o.route),
            });
        }
        let first = self.items.is_empty() || self.screen != Screen::Choice;
        let prev = if first { None } else { self.items.get(self.selected).map(|i| (i.role, i.option)) };
        self.errors = res.errors;
        self.selected = prev
            .and_then(|(r, o)| items.iter().position(|i| i.role == r && i.option == o))
            .or_else(|| items.iter().position(|i| i.role == Role::Eco))
            .unwrap_or(0);
        self.items = items;
        self.screen = Screen::Choice;
        self.refining = partial;
        if first || !partial {
            self.fit_pending = first;
        }
    }

    /// Guidage réel si la plateforme fournit une position, sinon démo simulée.
    fn start_nav(&mut self) {
        self.start_nav_with(crate::platform::location().is_none());
    }

    fn start_nav_with(&mut self, demo: bool) {
        if let Some(j) = self.job.take() {
            // Le guidage prime : on arrête la recherche d'améliorations.
            j.cancel.store(true, Ordering::Relaxed);
            self.abort.abort();
            self.refining = false;
        }
        let (Some(it), Some(to)) = (self.items.get(self.selected), self.to.place.clone()) else { return };
        let intent = match it.role {
            Role::Fast => Intent::Fast,
            Role::Eco => Intent::Eco,
            _ => Intent::Compromise,
        };
        let dest = json!({ "lat": to.lat, "lon": to.lon, "label": to.label });
        let title = match it.role {
            Role::Eco => "Éco".to_string(),
            Role::Fast => "Rapide".to_string(),
            _ => "Compromis".to_string(),
        };
        // Gain estimé face au Rapide (référence) : seulement si les deux coûts sont complets.
        let saving = self.items.iter().find(|i| i.role == Role::Fast).and_then(|f| match (f.cost.total_euros, it.cost.total_euros) {
            (Some(a), Some(b)) if f.cost.complete && it.cost.complete => Some(a - b),
            _ => None,
        });
        let mut nav = NavSession::new(it.route.clone(), title, it.color, dest, intent, !demo);
        nav.saving = saving;
        nav.origin_label = self.from.text.clone();
        self.nav = Some(nav);
    }

    /* ----------------------------- panneau ----------------------------- */

    fn header(&mut self, ui: &mut egui::Ui, title: &str, subtitle: Option<String>, back: bool) -> bool {
        let mut went_back = false;
        ui.horizontal(|ui| {
            if back {
                if theme::round_button(ui, 40.0, |p, c| icons::back(p, c, 8.0, TEXT())).clicked() {
                    went_back = true;
                }
            } else if let Some(m) = &self.mascot {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                ui.painter().circle_filled(rect.center(), 22.0, ACCENT_SOFT());
                ui.painter().image(m.id(), rect.shrink(2.0), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(xbold(title, 22.0));
                if let Some(s) = subtitle {
                    ui.label(body(s, 13.0));
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !back && theme::round_button(ui, 40.0, |p, c| icons::sliders(p, c, 9.0, TEXT())).clicked() {
                    self.screen = Screen::Settings;
                }
            });
        });
        went_back
    }

    fn endpoint_row(ui: &mut egui::Ui, hint: &str, e: &mut Endpoint, filled: bool) {
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(Vec2::new(22.0, 30.0), Sense::hover());
            if filled {
                ui.painter().circle_filled(dot.center(), 6.5, ACCENT);
            } else {
                ui.painter().circle_stroke(dot.center(), 6.0, Stroke::new(3.0, ACCENT));
            }
            let w = ui.available_width() - 44.0;
            let r = ui.add(
                egui::TextEdit::singleline(&mut e.text)
                    .hint_text(RichText::new(hint).color(Color32::from_rgb(0x9A, 0x96, 0xB0)))
                    .font(FontId::new(16.0, bold_family()))
                    .frame(egui::Frame::NONE)
                    .desired_width(w),
            );
            if r.changed() {
                e.place = None;
                e.edited = Some(Instant::now());
            }
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                e.last_query.clear();
                e.edited = Some(Instant::now() - Duration::from_secs(1));
            }
        });
    }

    fn plan_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.header(
            ui,
            "Où va-t-on ?",
            Some(format!("{} · {}", self.profile.name, euros(self.profile.price).replace(" €", " €/L"))),
            true,
        ) {
            self.screen = Screen::Home;
            return;
        }
        ui.add_space(10.0);
        // Bloc des deux lieux.
        let frame = egui::Frame::new().fill(SURFACE2()).corner_radius(CornerRadius::same(16)).inner_margin(egui::Margin::symmetric(12, 8));
        let swap_pos = frame
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                Self::endpoint_row(ui, "Départ", &mut self.from, false);
                let r = ui.min_rect();
                ui.painter().line_segment(
                    [Pos2::new(r.left() + 11.0, r.bottom() - 2.0), Pos2::new(r.left() + 11.0, r.bottom() + 12.0)],
                    Stroke::new(2.0, Color32::from_rgb(0xC9, 0xBC, 0xEA)),
                );
                ui.add(egui::Separator::default().spacing(4.0));
                Self::endpoint_row(ui, "Arrivée", &mut self.to, true);
                r.right_center()
            })
            .inner;
        let _ = swap_pos;
        let fr = ui.min_rect();
        let swap_rect = Rect::from_center_size(Pos2::new(fr.right() - 34.0, fr.bottom() - 62.0), Vec2::splat(34.0));
        let sw = ui.interact(swap_rect, ui.id().with("swap"), Sense::click());
        ui.painter().circle(swap_rect.center(), 17.0, if sw.hovered() { ACCENT_SOFT() } else { SURFACE() }, Stroke::new(1.0, LINE()));
        icons::swap(ui.painter(), swap_rect.center(), 7.0, TEXT());
        if sw.clicked() {
            std::mem::swap(&mut self.from, &mut self.to);
        }
        // Suggestions.
        for which in 0..2 {
            let e = if which == 0 { &mut self.from } else { &mut self.to };
            if e.place.is_none() && !e.suggestions.is_empty() {
                let mut pick = None;
                ui.add_space(4.0);
                for (i, s) in e.suggestions.iter().enumerate() {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(rect, CornerRadius::same(10), SURFACE2());
                    }
                    ui.painter().circle_filled(rect.left_center() + Vec2::new(16.0, 0.0), 11.0, ACCENT_SOFT());
                    ui.painter().circle_filled(rect.left_center() + Vec2::new(16.0, 0.0), 3.5, ACCENT);
                    let mut label = s.label.clone();
                    if label.chars().count() > 46 {
                        label = label.chars().take(45).collect::<String>() + "…";
                    }
                    ui.painter().text(
                        rect.left_center() + Vec2::new(36.0, 0.0),
                        Align2::LEFT_CENTER,
                        label,
                        FontId::new(14.5, bold_family()),
                        TEXT(),
                    );
                    if resp.clicked() {
                        pick = Some(i);
                    }
                }
                if let Some(i) = pick {
                    let s = e.suggestions[i].clone();
                    e.text = s.label.clone();
                    e.last_query = s.label.clone();
                    e.place = Some(s);
                    e.suggestions.clear();
                }
            }
        }
        if self.from.place.is_none()
            && let Some(loc) = platform::location()
        {
            ui.add_space(6.0);
            if self.locating.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(body("Recherche de ta position…", 13.0));
                });
            } else if theme::chip(ui, "Ma position", false).clicked() {
                self.locate_msg = None;
                self.locating = Some(Instant::now());
                loc.start();
            }
            if let Some(m) = &self.locate_msg {
                ui.label(RichText::new(m).color(DANGER).size(12.5));
            }
        }
        if let Some(d) = &self.to.place
            && let Some(t) = self.store.last_trip_to(d.lat, d.lon)
            && t.saving_available
            && t.saving > 0.005
        {
            ui.add_space(6.0);
            egui::Frame::new().fill(ECO_SOFT()).corner_radius(CornerRadius::same(12)).inner_margin(egui::Margin::symmetric(10, 6)).show(
                ui,
                |ui| {
                    ui.label(
                        RichText::new(format!("La dernière fois, l'Éco t'a fait gagner {}. Je compare les trois routes.", euros(t.saving)))
                            .size(13.0)
                            .color(ECO_INK)
                            .family(bold_family()),
                    );
                },
            );
        }
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
            let p = &mut self.profile;
            for (label, flag) in [
                ("Sans péage", &mut p.no_tolls),
                ("Sans autoroute", &mut p.no_highways),
                ("Gros axes", &mut p.force_main_axes),
                ("Extremiling", &mut p.extreme),
            ] {
                if theme::chip(ui, label, *flag).clicked() {
                    *flag = !*flag;
                }
            }
        });
        ui.add_space(8.0);
        if let Some(j) = &self.job {
            self.progress_block(ui, j.progress.clone(), j.started.elapsed().as_secs());
            ui.add_space(6.0);
            if theme::secondary_button(ui, "Annuler").clicked() {
                j.cancel.store(true, Ordering::Relaxed);
                self.abort.abort();
            }
        } else {
            let ready = self.from.place.is_some() && self.to.place.is_some();
            if theme::primary_button(ui, "Comparer", ready).clicked() {
                self.start(ctx);
            }
            if let Some(e) = &self.error {
                ui.add_space(4.0);
                ui.label(RichText::new(e).color(DANGER).size(13.5));
            }
            ui.add_space(2.0);
            ui.label(body("Éco, Compromis et Rapide : durée, carburant et péages comparés.", 12.5));
        }
    }

    fn progress_block(&self, ui: &mut egui::Ui, step: String, secs: u64) {
        let frame = egui::Frame::new().fill(ACCENT_SOFT()).corner_radius(CornerRadius::same(16)).inner_margin(egui::Margin::same(14));
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(bold("Je compare les routes…", 16.0));
            ui.label(body(format!("{step}  ·  {secs} s"), 13.0));
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), Sense::hover());
            ui.painter().rect_filled(rect, CornerRadius::same(3), Color32::from_rgb(0xD9, 0xCE, 0xF3));
            let t = (ui.input(|i| i.time) * 0.9).fract() as f32;
            let w = rect.width() * 0.3;
            let x = rect.left() + (rect.width() + w) * t - w;
            let bar = Rect::from_min_max(Pos2::new(x.max(rect.left()), rect.top()), Pos2::new((x + w).min(rect.right()), rect.bottom()));
            if bar.width() > 0.0 {
                ui.painter().rect_filled(bar, CornerRadius::same(3), ACCENT);
            }
        });
    }

    fn role_style(role: Role) -> (&'static str, Color32, Color32, Color32) {
        match role {
            Role::Eco => ("ÉCO", ECO, Color32::WHITE, ECO_SOFT()),
            Role::Compromise => ("COMPROMIS", COMP, TEXT(), COMP_SOFT()),
            Role::Fast => ("RAPIDE", LINE(), TEXT(), FAST_SOFT()),
            Role::Variant => ("VARIANTE", LINE(), TEXT2(), SURFACE2()),
        }
    }

    /// Carte d'itinéraire (gabarit commun à tous les rôles).
    fn route_card(&self, ui: &mut egui::Ui, i: usize) -> Response2 {
        let it = &self.items[i];
        let sel = i == self.selected;
        let (label, chip_bg, chip_fg, tint) = Self::role_style(it.role);
        let h = if it.sub.is_empty() { 100.0 } else { 118.0 };
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::click());
        let accent = match it.role {
            Role::Eco => ECO,
            Role::Compromise => COMP,
            Role::Fast => FAST,
            Role::Variant => TEXT2(),
        };
        let p = ui.painter();
        p.rect_filled(
            rect,
            CornerRadius::same(16),
            if sel {
                tint
            } else if resp.hovered() {
                SURFACE2()
            } else {
                SURFACE()
            },
        );
        p.rect_stroke(
            rect,
            CornerRadius::same(16),
            Stroke::new(if sel { 2.0 } else { 1.0 }, if sel { accent } else { LINE() }),
            StrokeKind::Inside,
        );
        let l = rect.left() + 14.0;
        // pastille de rôle
        let g = p.layout_no_wrap(label.to_string(), FontId::new(12.5, bold_family()), chip_fg);
        let chip = Rect::from_min_size(Pos2::new(l, rect.top() + 12.0), Vec2::new(g.size().x + 20.0, 24.0));
        p.rect_filled(chip, CornerRadius::same(7), chip_bg);
        p.galley(chip.center() - g.size() / 2.0, g, chip_fg);
        if !it.title.is_empty() && it.option {
            p.text(
                Pos2::new(chip.right() + 8.0, chip.center().y),
                Align2::LEFT_CENTER,
                &it.title,
                FontId::new(13.0, bold_family()),
                TEXT2(),
            );
        }
        // péage à droite
        let toll_known = it.cost.toll_euros;
        let (toll_txt, toll_col) = match (it.cost.complete, toll_known) {
            (true, Some(t)) if t >= 0.005 => (format!("péage {}", euros(t)), TOLL),
            (true, _) => ("sans péage".to_string(), TEXT2()),
            _ => ("péage inconnu".to_string(), TOLL),
        };
        p.text(Pos2::new(rect.right() - 14.0, chip.center().y), Align2::RIGHT_CENTER, toll_txt, FontId::new(14.0, bold_family()), toll_col);
        // durée
        let y = rect.top() + 58.0;
        p.text(Pos2::new(l, y), Align2::LEFT_CENTER, duration(it.route.seconds), FontId::new(28.0, xbold_family()), TEXT());
        // gain à droite
        match (it.role, self.fast_total, it.cost.total_euros) {
            (Role::Fast, _, _) => {
                p.text(Pos2::new(rect.right() - 14.0, y), Align2::RIGHT_CENTER, "référence", FontId::new(15.0, bold_family()), TEXT2());
            }
            (_, Some(f), Some(c)) if it.cost.complete => {
                let g = f - c;
                let (txt, col) = if g >= 0.005 { (format!("−{}", euros(g)), ECO_INK) } else { (format!("+{}", euros(-g)), TOLL) };
                p.text(Pos2::new(rect.right() - 14.0, y), Align2::RIGHT_CENTER, txt, FontId::new(22.0, xbold_family()), col);
            }
            _ => {
                p.text(Pos2::new(rect.right() - 14.0, y), Align2::RIGHT_CENTER, "coût incertain", FontId::new(14.0, bold_family()), TOLL);
            }
        }
        // ligne du bas
        let fuel = it.cost.fuel_euros.map_or(String::new(), |f| format!("carburant {}", euros(f)));
        let line = if it.role == Role::Fast {
            fuel
        } else {
            let d = it.route.seconds - self.fast_seconds;
            let sign = if d >= 0.0 { "+" } else { "−" };
            format!("{sign}{} · {fuel}", duration(d))
        };
        p.text(Pos2::new(l, rect.top() + 84.0), Align2::LEFT_CENTER, line, FontId::new(13.5, theme::bold_family()), TEXT2());
        if !it.sub.is_empty() {
            p.text(Pos2::new(l, rect.top() + 104.0), Align2::LEFT_CENTER, &it.sub, FontId::new(12.5, FontFamily::Proportional), TEXT2());
        }
        Response2(resp)
    }

    /// Phrase du copilote pour la route choisie (`updateRouteStory`) : gain face au Rapide, jamais un chiffre inventé.
    fn copilot_say(&self) -> Option<String> {
        let it = self.items.get(self.selected)?;
        let eco = self.items.iter().find(|i| i.role == Role::Eco);
        let span = |m: i64| if m >= 60 { format!("{} h {:02}", m / 60, m % 60) } else { format!("{m} min") };
        let gain = |x: &Item| match (self.fast_total, x.cost.total_euros) {
            (Some(f), Some(c)) if x.cost.complete => Some(f - c),
            _ => None,
        };
        let minutes = |x: &Item| ((x.route.seconds - self.fast_seconds) / 60.0).round() as i64;
        Some(if it.role == Role::Fast {
            match eco.and_then(|e| gain(e).map(|g| (g, -minutes(e)))) {
                Some((g, m)) if g > 0.005 => {
                    format!(
                        "Le Rapide te coûte {} de plus{}",
                        euros(g),
                        if m > 0 { format!(" pour {} de moins.", span(m)) } else { ".".into() }
                    )
                }
                _ => "Le Rapide est la référence : les gains des autres routes se comptent par rapport à lui.".to_string(),
            }
        } else {
            let (name, article) = match it.role {
                Role::Eco => ("Éco", "L'"),
                Role::Variant => ("Variante", "La "),
                _ => ("Compromis", "Le "),
            };
            match gain(it) {
                Some(g) => {
                    let m = minutes(it);
                    format!(
                        "{article}{name} te fait gagner {}{}",
                        euros(g.max(0.0)),
                        if m > 1 { format!(" pour {} de plus.", span(m)) } else { " sans perdre de temps.".into() }
                    )
                }
                None => format!("Gain {} {name} à confirmer : estimation incomplète.", if it.role == Role::Eco { "de l'" } else { "du" }),
            }
        })
    }

    /// Ligne « route » (`routeLine`) : carburant, péage, distance.
    fn route_line(&self) -> Option<String> {
        let it = self.items.get(self.selected)?;
        let toll = if it.cost.complete {
            match it.cost.toll_euros {
                Some(t) if t > 0.005 => format!("péage {}", euros(t)),
                _ => "sans péage".to_string(),
            }
        } else {
            "péages à confirmer".to_string()
        };
        Some(
            [it.cost.fuel_euros.map(|f| format!("Carburant {}", euros(f))), Some(toll), Some(format!("{:.0} km", it.route.km))]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · "),
        )
    }

    fn choice_panel(&mut self, ui: &mut egui::Ui) {
        let sub = format!("{} → {}", short(&self.from.text), short(&self.to.text));
        if self.header(ui, "Choisis ta route", Some(sub), true) {
            self.screen = Screen::Plan;
            return;
        }
        ui.add_space(8.0);
        if self.refining
            && let Some(j) = &self.job
        {
            let step = j.progress.clone();
            let mut stop = false;
            egui::Frame::new().fill(ACCENT_SOFT()).corner_radius(CornerRadius::same(14)).inner_margin(egui::Margin::symmetric(12, 8)).show(
                ui,
                |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(bold("Je cherche de meilleures routes…", 14.0));
                            ui.label(body(step, 12.0));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if theme::chip(ui, "Arrêter", false).clicked() {
                                stop = true;
                            }
                        });
                    });
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 4.0), Sense::hover());
                    ui.painter().rect_filled(rect, CornerRadius::same(2), Color32::from_rgb(0xD9, 0xCE, 0xF3));
                    let t = (ui.input(|i| i.time) * 0.9).fract() as f32;
                    let w = rect.width() * 0.3;
                    let x = rect.left() + (rect.width() + w) * t - w;
                    let bar =
                        Rect::from_min_max(Pos2::new(x.max(rect.left()), rect.top()), Pos2::new((x + w).min(rect.right()), rect.bottom()));
                    if bar.width() > 0.0 {
                        ui.painter().rect_filled(bar, CornerRadius::same(2), ACCENT);
                    }
                },
            );
            if stop {
                j.cancel.store(true, Ordering::Relaxed);
                self.abort.abort();
                self.job = None;
                self.refining = false;
            }
            ui.add_space(6.0);
        }
        let mut clicked = None;
        let n = self.items.len();
        for i in 0..n {
            if self.items[i].option {
                continue;
            }
            if self.route_card(ui, i).0.clicked() {
                clicked = Some(i);
            }
        }
        let options: Vec<usize> = (0..n).filter(|&i| self.items[i].option).collect();
        if !options.is_empty() {
            ui.add_space(2.0);
            let head = ui.horizontal(|ui| {
                ui.label(bold(format!("Autres compromis ({})", options.len()), 15.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(body(if self.others_open { "Masquer" } else { "Voir" }, 14.0));
                });
            });
            if ui.interact(head.response.rect, ui.id().with("others"), Sense::click()).clicked() {
                self.others_open = !self.others_open;
            }
            if self.others_open {
                for i in options {
                    if self.route_card(ui, i).0.clicked() {
                        clicked = Some(i);
                    }
                }
            }
        }
        if let Some(i) = clicked {
            self.selected = i;
        }
        ui.add_space(6.0);
        if let (Some(say), Some(line)) = (self.copilot_say(), self.route_line()) {
            egui::Frame::new().fill(SURFACE2()).corner_radius(CornerRadius::same(14)).inner_margin(egui::Margin::symmetric(12, 8)).show(
                ui,
                |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(say).size(14.0).color(TEXT()).family(bold_family()));
                    ui.label(body(line, 12.5));
                },
            );
            ui.add_space(6.0);
        }
        let label = match self.items.get(self.selected).map(|i| i.role) {
            Some(Role::Eco) => "Démarrer en Éco",
            Some(Role::Fast) => "Démarrer en Rapide",
            Some(Role::Variant) => "Démarrer cette variante",
            _ => "Démarrer en Compromis",
        };
        if !self.items.is_empty() && theme::secondary_button(ui, "Détails de la route").clicked() {
            self.export_msg = None;
            self.screen = Screen::Detail;
        }
        ui.add_space(6.0);
        if theme::primary_button(ui, label, !self.items.is_empty()).clicked() {
            self.start_nav();
        }
        if !self.items.is_empty()
            && crate::platform::location().is_some()
            && theme::secondary_button(ui, "Essayer en démo (position simulée)").clicked()
        {
            self.start_nav_with(true);
        }
        ui.add_space(2.0);
        ui.label(body("Estimations calculées localement : pas une garantie de consommation.", 12.0));
        for e in self.errors.iter().take(2) {
            ui.label(body(e, 11.5));
        }
    }

    /* ------------------------------ carte ------------------------------ */

    fn map_ui(&mut self, ui: &mut egui::Ui) {
        let size = ui.available_size();
        let wide = size.x >= 760.0;
        self.panel_w = if wide { PANEL_W + 32.0 } else { 0.0 };
        if std::mem::take(&mut self.fit_pending)
            && self.screen == Screen::Choice
            && let Some(it) = self.items.get(self.selected)
        {
            let pad = if wide { Vec2::new(self.panel_w + 60.0, 60.0) } else { Vec2::new(40.0, size.y * 0.55) };
            self.map.fit(&it.points, size, pad);
            if wide {
                self.map.shift_px(Vec2::new(-self.panel_w / 2.0, 0.0));
            } else {
                self.map.shift_px(Vec2::new(0.0, size.y * 0.22));
            }
        }
        let show_routes = matches!(self.screen, Screen::Choice | Screen::Detail);
        let overlays: Vec<Overlay> = if show_routes {
            let mut v: Vec<Overlay> = self
                .items
                .iter()
                .enumerate()
                .map(|(i, it)| Overlay { points: &it.points, color: it.color, width: 7.0, selected: i == self.selected })
                .collect();
            // Bouchons (rouge) et ralentissements (orange) sur la route sélectionnée, au-dessus du tracé.
            if let Some(it) = self.items.get(self.selected) {
                for (pts, jam) in &it.jams {
                    let color = if *jam { Color32::from_rgb(0xB9, 0x1C, 0x1C) } else { Color32::from_rgb(0xF9, 0x73, 0x16) };
                    v.push(Overlay { points: pts, color, width: 7.0, selected: true });
                }
            }
            v
        } else {
            Vec::new()
        };
        let mut markers: Vec<(LatLon, Color32, &str)> = Vec::new();
        if let Some(p) = &self.from.place {
            markers.push(([p.lat, p.lon], ACCENT, ""));
        }
        if let Some(p) = &self.to.place {
            markers.push(([p.lat, p.lon], DANGER, ""));
        }
        let (response, rect) = self.map.show(ui, size, &overlays, &markers);
        if response.secondary_clicked()
            && let Some(p) = response.interact_pointer_pos()
        {
            self.map_pick = Some(self.map.screen_to_latlon(rect, p));
        }
        let pick = self.map_pick;
        response.context_menu(|ui| {
            let Some(ll) = pick else { return };
            let label = format!("Point sur la carte ({:.4}, {:.4})", ll[0], ll[1]);
            if ui.button("Départ ici").clicked() {
                self.from = Endpoint {
                    text: label.clone(),
                    place: Some(Place { label: label.clone(), lat: ll[0], lon: ll[1] }),
                    ..Endpoint::default()
                };
                self.screen = Screen::Plan;
                ui.close();
            }
            if ui.button("Arrivée ici").clicked() {
                self.to = Endpoint { text: label.clone(), place: Some(Place { label, lat: ll[0], lon: ll[1] }), ..Endpoint::default() };
                self.screen = Screen::Plan;
                ui.close();
            }
        });
        let ctx = ui.ctx().clone();
        // Boutons de carte (zoom), à droite.
        egui::Area::new(egui::Id::new("map-buttons"))
            .fixed_pos(Pos2::new(rect.right() - 16.0, rect.bottom() - 28.0))
            .pivot(Align2::RIGHT_BOTTOM)
            .show(&ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 10.0;
                if theme::round_button(ui, 46.0, |p, c| icons::plus(p, c, 8.0, TEXT())).clicked() {
                    self.map.zoom_by(1.0);
                }
                if theme::round_button(ui, 46.0, |p, c| icons::minus(p, c, 8.0, TEXT())).clicked() {
                    self.map.zoom_by(-1.0);
                }
                if show_routes && theme::round_button(ui, 46.0, |p, c| icons::expand(p, c, 8.0, TEXT())).clicked() {
                    self.fit_pending = true;
                }
            });
        // Panneau flottant.
        let (pos, pivot, width, max_h) = if wide {
            (rect.left_top() + Vec2::new(16.0, 16.0), Align2::LEFT_TOP, PANEL_W, rect.height() - 32.0)
        } else {
            (rect.left_bottom() + Vec2::new(10.0, -10.0), Align2::LEFT_BOTTOM, rect.width() - 20.0, rect.height() * 0.62)
        };
        egui::Area::new(egui::Id::new(("panel", self.screen as u8, self.job.is_some())))
            .fixed_pos(pos)
            .pivot(pivot)
            .default_size(Vec2::new(width, max_h))
            .order(egui::Order::Middle)
            .show(&ctx, |ui| {
                theme::card().show(ui, |ui| {
                    ui.set_width(width - 32.0);
                    egui::ScrollArea::vertical()
                        .id_salt(("panel", self.screen as u8, self.job.is_some()))
                        .max_height(max_h - 40.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.set_width(width - 32.0);
                            match self.screen {
                                Screen::Home => self.home_panel(ui),
                                Screen::Plan => self.plan_panel(ui, &ctx),
                                Screen::Choice => self.choice_panel(ui),
                                Screen::Menu => self.menu_panel(ui),
                                Screen::Settings => self.settings_panel(ui),
                                Screen::Bilan => self.bilan_panel(ui),
                                Screen::History => self.history_panel(ui),
                                Screen::Detail => self.detail_panel(ui),
                            }
                        });
                });
            });
    }

    /// Thème jour / nuit : mode choisi, soleil à la position du véhicule (ou au centre de la carte), tunnels.
    fn update_appearance(&mut self, ctx: &egui::Context) {
        use hc_core::appearance::{Mode, is_night};
        let mode = match self.store.appearance {
            Appearance::Auto => Mode::Auto,
            Appearance::Light => Mode::Day,
            Appearance::Dark => Mode::Night,
        };
        let (pos, tunnel) = match &self.nav {
            Some(n) => n.night_context(),
            None => (self.map.center_latlon(), false),
        };
        let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(f64::NAN, |d| d.as_millis() as f64);
        let dark = is_night(mode, now_ms, pos[0], pos[1], tunnel, self.store.tunnel_theme);
        if dark != theme::is_dark() {
            theme::set_dark(dark);
            theme::apply_visuals(ctx);
            ctx.request_repaint();
        }
        self.map.dark = dark;
    }

    /// Dessine l'écran (à appeler à chaque image).
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.poll(&ctx);
        self.update_appearance(&ctx);
        if self.nav.is_some() {
            let mut quit = false;
            let (backend, profile) = (self.backend.clone(), self.profile.clone());
            egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
                if let Some(n) = &mut self.nav {
                    n.danger_on = self.store.danger_zones;
                    n.view_3d = self.store.view_3d;
                    n.month_line = format!("Ce mois : {} sur {} d'objectif", euros(self.store.month_saving()), euros(self.store.goal));
                    quit = n.ui(ui, &mut self.map, &backend, &profile);
                }
            });
            if let Some(n) = &mut self.nav
                && n.arrived()
                && !n.recorded
            {
                n.recorded = true;
                self.store.record_trip(n.trip());
            }
            if quit {
                self.nav = None;
                self.map.locked = false;
                self.map.rotation = 0.0;
                self.map.tilt = 0.0;
                self.fit_pending = true;
            }
            return;
        }
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| self.map_ui(ui));
        // Le profil modifié (réglages, pastilles du planificateur) est conservé dès qu'on relâche la souris.
        if self.profile != self.store.profile && !ui.input(|i| i.pointer.any_down()) {
            self.store.profile = self.profile.clone();
            self.store.save();
        }
    }
}

struct Response2(egui::Response);

const GRAY_ROUTE: Color32 = Color32::from_rgb(0x8D, 0x95, 0xA4);

use egui::FontFamily;
use theme::{bold_family, xbold_family};

/// Portions de la route touchées par les mesures de trafic encore valides, prêtes à tracer.
fn jam_lines(r: &Route) -> Vec<(Vec<LatLon>, bool)> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_millis() as f64);
    let obs = crate::traffic::shared().lock().unwrap().snapshot(now);
    if obs.is_empty() {
        return Vec::new();
    }
    let (c, cum) = (r.coordinates(), r.cumulative());
    hc_core::traffic::jam_runs(r, &obs, now)
        .into_iter()
        .map(|(from, to, jam)| {
            let mut pts = vec![r.geom.point_at(from)];
            pts.extend((1..c.len().saturating_sub(1)).filter(|&i| cum[i] > from && cum[i] < to).map(|i| c[i]));
            pts.push(r.geom.point_at(to));
            (pts, jam)
        })
        .collect()
}

/// Ligne d'information trafic d'une carte : fermeture devant, ou retard de 1 min et plus.
fn traffic_sub(r: &Route) -> String {
    match &r.traffic {
        Some(t) if t.closed_ahead => "Route fermée devant (mesure en direct)".to_string(),
        Some(t) => match t.delay_seconds {
            Some(d) if d >= 60.0 => format!("dont +{:.0} min de trafic", (d / 60.0).round()),
            _ => String::new(),
        },
        None => String::new(),
    }
}

fn short(s: &str) -> String {
    let first = s.split(',').next().unwrap_or(s).trim();
    if first.chars().count() > 22 { first.chars().take(21).collect::<String>() + "…" } else { first.to_string() }
}
