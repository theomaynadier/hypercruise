//! Écran principal : planification (lieux, options), choix d'itinéraire (cartes Éco / Compromis /
//! Rapide) et carte. Même organisation que l'application d'origine : cartes flottantes sur la carte.

use crate::engine::{Backend, EngineNative, segments_dir};
use crate::icons;
use crate::mascot::Mascot;
use crate::navigation::{Act as NavAct, Intent, NavSession};
use crate::places::{self, Kind, Place, Suggestion};
use crate::platform;
use crate::store::{self, Appearance, Store};
use crate::theme::{self, *};
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use hc_core::costs::{CostBreakdown, cost_breakdown};
use hc_core::planner::{PlanError, PlanResult, Planner};
use hc_core::profile::Profile;
use hc_core::route::Route;
use hc_map::{LatLon, MapView, Overlay};
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

mod choice;
mod garage;
mod home;
mod pick;
mod screens;
mod shell;
mod widgets;
pub(crate) use home::menu_row;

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
    suggestions: Vec<Suggestion>,
    last_query: String,
    edited: Option<Instant>,
    /// Requête en cours : une nouvelle frappe remplace le récepteur, l'ancienne réponse est donc ignorée.
    rx: Option<Receiver<Result<Vec<Suggestion>, String>>>,
    /// Erreur de la dernière recherche (réseau), pour proposer « Réessayer ».
    err: Option<String>,
    /// Une recherche a abouti pour `last_query` (distingue « aucun résultat » de « pas encore cherché »).
    searched: bool,
}

impl Endpoint {
    fn with_place(place: Place) -> Self {
        Self { text: place.label.clone(), last_query: place.label.clone(), place: Some(place), ..Self::default() }
    }
    fn pick(&mut self, s: Suggestion) {
        *self = Self::with_place(s.place);
    }
}

/// Point de départ ou d'arrivée.
#[derive(Clone, Copy, PartialEq)]
enum Which {
    From,
    To,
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
    /// Où l'on sort, où l'on rentre ; ou « même route que… » (vide sinon).
    note: String,
    color: Color32,
    route: Route,
    /// Comment la route a été trouvée : le recalcul en guidage repart dans le même esprit.
    strategy: Option<serde_json::Map<String, serde_json::Value>>,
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
    Garage,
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
    ctx: egui::Context,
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
    mascot: Mascot,
    auto: Option<(String, String)>,
    nav: Option<Arc<Mutex<NavSession>>>,
    auto_nav: bool,
    panel_w: f32,
    sheet: shell::Sheet,
    /// Nom ou condition de la dernière tenue touchée.
    skin_tip: Option<String>,
    /// Centrer la carte sur le prochain point GPS (bouton de localisation).
    center_next: bool,
    others_open: bool,
    /// Demandes « Chercher d'autres compromis » déjà faites pour ce trajet, tracés connus avant la dernière, et son bilan.
    rounds: usize,
    known_options: Vec<Vec<LatLon>>,
    plan_ends: Option<(Place, Place)>,
    more_msg: Option<&'static str>,
    /// Vrai tant que le plan affiche un résultat intermédiaire (la recherche continue).
    refining: bool,
    store: Store,
    /// Historique : trajets terminés (vrai) ou destinations (faux).
    trips_view: bool,
    about_open: bool,
    /// Parties dépliées des pages : voiture, objectif, feuille de route, lieu en cours de modification.
    car_open: bool,
    goal_open: bool,
    steps_open: bool,
    place_open: Option<&'static str>,
    export_msg: Option<String>,
    maps_job: Option<crate::maps::Job>,
    /// Arrêt dur du moteur (le bouton Annuler coupe aussi les recherches en cours).
    abort: hc_brouter::router::local::AbortHandle,
    /// Recherche de mise à jour en cours (résultat reçu par le canal) et dernier résultat.
    updater: crate::update::Updater,
    /// Bilan : nombre de mois en arrière affichés (0 = ce mois-ci).
    bilan_back: u32,
    /// « Ma position » demandée : on attend le premier point GPS.
    locating: Option<Instant>,
    /// Champ qui recevra la position GPS.
    locating_for: Which,
    locate_msg: Option<String>,
    /// Champ en cours de saisie (suggestions affichées sous lui).
    active: Option<Which>,
    /// Champ qui doit prendre le focus à la prochaine image.
    focus_req: Option<Which>,
    /// Faux tant que l'écran de planification n'a pas été ouvert (premier focus, position par défaut).
    plan_entered: bool,
    /// Mode « placer le repère » : champ à remplir avec le centre de la carte.
    pin_for: Option<Which>,
    /// Cartes RD5 à télécharger avant de pouvoir calculer le trajet demandé.
    map_need: Vec<&'static str>,
    /// Lancer le calcul dès que le téléchargement est terminé.
    map_then_plan: bool,
    /// Adresse à enregistrer comme « home » ou « work » (choisie dans l'écran de planification).
    assign: Option<&'static str>,
    keyboard_up: bool,
    /// Géocodage inverse en cours : champ concerné, point et réponse.
    reverse_rx: Option<(Which, [f64; 2], Receiver<Option<String>>)>,
    maps_msg: Option<Result<String, String>>,
}

impl App {
    pub fn new(ctx: &egui::Context) -> Self {
        theme::apply(ctx);
        let native = EngineNative::new(segments_dir());
        let abort = native.abort_handle();
        let backend = Backend { native, planner: Planner { parallel: crate::engine::default_parallelism(), ..Planner::default() } };
        let store = Store::load();
        let restored = (std::env::var_os("HC_SCREEN").is_none() && std::env::var_os("HC_AUTOPLAN").is_none())
            .then(|| store.last_plan.clone())
            .flatten();
        let endpoint = |s: &store::Saved| Endpoint::with_place(Place { label: s.label.clone(), lat: s.lat, lon: s.lon });
        let auto = std::env::var("HC_AUTOPLAN").ok().and_then(|v| v.split_once('|').map(|(a, b)| (a.to_string(), b.to_string())));
        let mut map = MapView::new(ctx.clone());
        // On ouvre sur un lieu connu, jamais sur une carte de France vide de sens.
        if let Some(p) = store.home.as_ref().or(store.destinations.first()) {
            map.set_view([p.lat, p.lon], 13.5);
        }
        Self {
            ctx: ctx.clone(),
            map,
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
                Ok("garage") => Screen::Garage,
                Ok("bilan") => Screen::Bilan,
                Ok("trips") | Ok("history") => Screen::History,
                _ if auto.is_some() || restored.is_some() => Screen::Plan,
                _ => Screen::Home,
            },
            fast_seconds: 0.0,
            fast_total: None,
            mascot: Mascot::default(),
            nav: None,
            auto_nav: std::env::var("HC_AUTONAV").is_ok(),
            auto,
            panel_w: PANEL_W,
            sheet: shell::Sheet::default(),
            skin_tip: None,
            center_next: false,
            others_open: false,
            rounds: 0,
            known_options: Vec::new(),
            plan_ends: None,
            more_msg: None,
            refining: false,
            store,
            trips_view: std::env::var("HC_SCREEN").is_ok_and(|v| v == "trips"),
            about_open: false,
            car_open: false,
            goal_open: false,
            steps_open: false,
            place_open: None,
            export_msg: None,
            maps_job: None,
            abort,
            updater: crate::update::Updater::default(),
            bilan_back: 0,
            locating: None,
            locating_for: Which::From,
            locate_msg: None,
            active: None,
            focus_req: None,
            plan_entered: false,
            pin_for: None,
            map_need: Vec::new(),
            map_then_plan: false,
            assign: None,
            keyboard_up: false,
            reverse_rx: None,
            maps_msg: None,
        }
    }

    fn start(&mut self, ctx: &egui::Context) {
        self.rounds = 0;
        self.more_msg = None;
        let (Some(a), Some(b)) = (self.from.place.clone(), self.to.place.clone()) else {
            self.error = Some("Choisis un départ et une arrivée dans les suggestions.".into());
            return;
        };
        self.error = None;
        let dir = segments_dir();
        let tiles = crate::maps::needed((a.lat, a.lon), (b.lat, b.lon));
        if tiles.is_empty() {
            self.error = Some("Ce trajet sort de la zone couverte (France et pays voisins).".into());
            return;
        }
        let need = crate::maps::missing(&dir, &tiles);
        if !need.is_empty() {
            self.map_need = need;
            return;
        }
        self.map_need.clear();
        self.store.remember_destination(&b.label, b.lat, b.lon);
        let saved = |p: &Place| store::Saved { label: p.label.clone(), lat: p.lat, lon: p.lon, at: String::new() };
        self.store.last_plan = Some((saved(&a), saved(&b)));
        self.store.save();
        self.plan_ends = Some((a.clone(), b.clone()));
        self.launch(ctx, a, b, None);
    }

    /// « Chercher d'autres compromis » : élargit la recherche du trajet affiché, dont les cartes restent utilisables.
    fn start_more(&mut self, ctx: &egui::Context) {
        // Les lieux du trajet affiché, pas ceux d'une saisie en cours.
        let Some((a, b)) = self.plan_ends.clone().filter(|_| self.job.is_none()) else { return };
        self.more_msg = None;
        self.known_options = self.items.iter().filter(|i| i.role == Role::Compromise).map(|i| i.points.clone()).collect();
        self.refining = true;
        self.launch(ctx, a, b, Some(self.rounds));
        self.rounds += 1;
    }

    /// Lance le calcul dans son fil ; `more` : demande supplémentaire de compromis.
    fn launch(&mut self, ctx: &egui::Context, a: Place, b: Place, more: Option<usize>) {
        let (tx, rx): (Sender<Msg>, Receiver<Msg>) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        self.job = Some(Job { rx, progress: "Démarrage…".into(), cancel: cancel.clone(), started: Instant::now() });
        let (backend, profile, ctx) = (self.backend.clone(), self.profile.clone(), ctx.clone());
        crate::traffic::lock().configure(&self.store.tomtom_key, self.store.traffic_routing);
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
            planner.more = more;
            let (stx, sctx) = (tx.clone(), ctx.clone());
            planner.on_snapshot = Some(Box::new(move |r| {
                let _ = stx.send(Msg::Snapshot(Box::new(r)));
                sctx.request_repaint();
            }));
            let mut shared = crate::traffic::SharedTraffic;
            let traffic: Option<&mut dyn hc_core::planner::Traffic> =
                if hc_core::planner::Traffic::enabled(&shared) { Some(&mut shared) } else { None };
            let res = planner.plan(native, traffic, &from, &to, &profile, None, cancel, &mut progress, None);
            // Réglages propres à ce calcul : le recalcul de guidage partage ce planificateur et ne les veut pas.
            planner.anytime = false;
            planner.on_snapshot = None;
            planner.more = None;
            let _ = tx.send(Msg::Done(Box::new(res)));
            ctx.request_repaint();
        });
    }

    /// Traite tout ce qui arrive en arrière-plan (GPS, cartes, calcul, recherches) ; appelé à chaque image.
    fn poll(&mut self, ctx: &egui::Context) {
        self.poll_location(ctx);
        self.poll_autoplan(ctx);
        self.poll_maps(ctx);
        self.poll_job(ctx);
        self.poll_search(ctx);
        self.poll_reverse();
    }

    /// « Ma position » : attend le premier point GPS, avec délai.
    fn poll_location(&mut self, ctx: &egui::Context) {
        if let (Some(since), Some(loc)) = (self.locating, platform::location()) {
            if let Some(fix) = loc.take_fix() {
                let label = "Ma position".to_string();
                if std::mem::take(&mut self.center_next) {
                    self.map.set_view([fix.lat, fix.lon], 15.0);
                }
                let e = Endpoint::with_place(Place { label, lat: fix.lat, lon: fix.lon });
                let which = self.locating_for;
                *self.endpoint(which) = e;
                if self.screen == Screen::Plan && self.active.is_some() && self.endpoint(which.other()).place.is_none() {
                    // Le clavier s'était refermé pendant la recherche : on rend la main au champ qui reste à remplir.
                    self.focus_req = Some(which.other());
                }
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
    }

    /// Dossier de test `HC_AUTOPLAN` : remplit départ/arrivée puis lance le calcul.
    fn poll_autoplan(&mut self, ctx: &egui::Context) {
        if let Some((a, b)) = self.auto.clone() {
            for (e, text) in [(&mut self.from, a), (&mut self.to, b)] {
                if e.place.is_none() && e.text.is_empty() {
                    e.text = text;
                    e.edited = Some(Instant::now() - Duration::from_secs(1));
                } else if e.place.is_none()
                    && let Some(s) = e.suggestions.first().cloned()
                {
                    e.pick(s);
                }
            }
            if self.from.place.is_some() && self.to.place.is_some() {
                self.auto = None;
                self.start(ctx);
            }
        }
    }

    /// Fin du téléchargement des cartes ; relance le calcul si c'était ce qui manquait.
    fn poll_maps(&mut self, ctx: &egui::Context) {
        if let Some(job) = &self.maps_job {
            let finished = job.result.lock().unwrap().take();
            if let Some(r) = finished {
                let ok = r.is_ok();
                self.maps_msg = Some(r.map(|()| format!("{} terminé", job.label)));
                self.maps_job = None;
                if ok && std::mem::take(&mut self.map_then_plan) {
                    self.map_need.clear();
                    self.start(ctx);
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(250));
            }
        }
    }

    /// Messages du fil de calcul : progression, résultats intermédiaires, résultat final.
    fn poll_job(&mut self, ctx: &egui::Context) {
        if let Some(job) = &mut self.job {
            let mut done = None;
            let mut snap = None;
            let mut lost = false;
            loop {
                match job.rx.try_recv() {
                    Ok(Msg::Progress(s)) => job.progress = s,
                    Ok(Msg::Snapshot(r)) => snap = Some(r),
                    Ok(Msg::Done(r)) => done = Some(r),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        lost = true;
                        break;
                    }
                }
            }
            // Le fil de calcul est mort sans répondre : sans cela le chargement tournerait indéfiniment.
            if done.is_none() && lost {
                done = Some(Box::new(Err("Le calcul s'est arrêté de façon inattendue".to_string().into())));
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
    }

    /// Recherche d'adresses des deux champs : réponses reçues et nouvelles requêtes (anti-rebond).
    fn poll_search(&mut self, ctx: &egui::Context) {
        let near = self.search_bias();
        for e in [&mut self.from, &mut self.to] {
            if let Some(rx) = &e.rx
                && let Ok(r) = rx.try_recv()
            {
                e.rx = None;
                e.searched = true;
                match r {
                    Ok(v) => {
                        e.suggestions = v;
                        e.err = None;
                    }
                    Err(m) => {
                        e.suggestions.clear();
                        e.err = Some(m);
                    }
                }
            }
            if let Some(t) = e.edited {
                if t.elapsed() > Duration::from_millis(350) && e.text.trim().chars().count() >= 3 && e.text != e.last_query {
                    e.edited = None;
                    e.last_query = e.text.clone();
                    e.err = None;
                    e.searched = false;
                    let (tx, rx) = channel();
                    e.rx = Some(rx); // remplace une éventuelle requête périmée
                    let (q, c) = (e.text.clone(), ctx.clone());
                    std::thread::spawn(move || {
                        let _ = tx.send(places::search(&q, near));
                        c.request_repaint();
                    });
                } else {
                    ctx.request_repaint_after(Duration::from_millis(100));
                }
            }
            if e.rx.is_some() {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
    }

    /// Géocodage inverse : remplace le libellé d'un point posé sur la carte.
    fn poll_reverse(&mut self) {
        if let Some((which, ll, rx)) = &self.reverse_rx
            && let Ok(label) = rx.try_recv()
        {
            let (which, ll) = (*which, *ll);
            self.reverse_rx = None;
            let e = if which == Which::From { &mut self.from } else { &mut self.to };
            if let (Some(label), Some(p)) = (label, e.place.as_mut())
                && (p.lat - ll[0]).abs() < 1e-9
                && (p.lon - ll[1]).abs() < 1e-9
            {
                p.label = label.clone();
                e.text = label.clone();
                e.last_query = label;
            }
        }
    }

    /// Centre de recherche des adresses : position GPS du départ, sinon centre de la carte.
    fn search_bias(&self) -> Option<(f64, f64)> {
        let c = self.map.center_latlon();
        Some((c[0], c[1]))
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
                "economy" => (Role::Eco, ECO()),
                "fast" => (Role::Fast, FAST()),
                "variant" => (Role::Variant, GRAY_ROUTE),
                _ => (Role::Compromise, COMP()),
            };
            let _ = hex(r.color, color);
            items.push(Item {
                role,
                title: r.route.label.clone(),
                sub: traffic_sub(&r.route),
                note: choice::note(&r.selection_reasons, &choice::bypasses(r.routing_strategy.as_ref()), &r.route),
                color,
                points: r.route.coordinates().to_vec(),
                cost: cost_breakdown(&r.route, p),
                route: r.route.clone(),
                strategy: r.routing_strategy.clone(),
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
                note: String::new(),
                color: COMP(),
                points: o.route.coordinates().to_vec(),
                cost: cost_breakdown(&o.route, p),
                route: o.route.clone(),
                strategy: Some(o.routing_strategy.clone()),
                option: true,
                jams: jam_lines(&o.route),
            });
        }
        // Les autres compromis du moins de péage au plus de péage (inconnu en dernier) ; les cartes gardent leur ordre.
        let toll = |i: &Item| i.cost.toll_euros.filter(|_| i.cost.complete).unwrap_or(f64::INFINITY);
        items.sort_by(|a, b| a.option.cmp(&b.option).then(if a.option { toll(a).total_cmp(&toll(b)) } else { std::cmp::Ordering::Equal }));
        let first = self.items.is_empty() || self.screen != Screen::Choice;
        let prev = if first { None } else { self.items.get(self.selected).map(|i| (i.role, i.option, i.points.clone())) };
        self.errors = res.errors;
        self.selected = prev
            .and_then(|(r, o, pts)| {
                // Le même tracé d'abord : une nouvelle recherche ne doit pas changer le trajet choisi sans le dire.
                let same = items.iter().position(|i| i.role == r && i.points == pts);
                same.or_else(|| items.iter().position(|i| i.role == r && i.option == o))
            })
            .or_else(|| items.iter().position(|i| i.role == Role::Eco))
            .unwrap_or(0);
        self.items = items;
        if self.rounds > 0 && !partial {
            let fresh = self.items.iter().any(|i| i.role == Role::Compromise && !self.known_options.contains(&i.points));
            self.more_msg = Some(if fresh { "Nouveaux compromis trouvés." } else { "Rien de mieux cette fois." });
            self.others_open = true;
        }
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
        nav.strategy = it.strategy.clone();
        nav.origin_label = self.from.text.clone();
        let nav = Arc::new(Mutex::new(nav));
        NavSession::watch(&nav, &self.ctx, &self.backend, &self.profile);
        self.nav = Some(nav);
    }

    /* ----------------------------- panneau ----------------------------- */

    fn header(&mut self, ui: &mut egui::Ui, title: &str, subtitle: Option<String>, back: bool) -> bool {
        let mut went_back = false;
        ui.horizontal(|ui| {
            if back {
                if theme::round_button(ui, 44.0, |p, c| icons::back(p, c, 8.0, TEXT())).clicked() {
                    went_back = true;
                }
            } else {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                self.mascot.badge(ui.painter(), rect.center(), 22.0, self.store.skin());
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if subtitle.is_none() {
                    ui.add_space(5.0);
                }
                ui.label(xbold(title, if subtitle.is_none() { 26.0 } else { 22.0 }));
                if let Some(s) = subtitle {
                    ui.label(body(s, 13.0));
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !back && theme::round_button(ui, 44.0, |p, c| icons::sliders(p, c, 9.0, TEXT())).clicked() {
                    self.screen = Screen::Settings;
                }
            });
        });
        went_back
    }

    fn progress_block(&self, ui: &mut egui::Ui, step: String, secs: u64) {
        let frame = egui::Frame::new().fill(ACCENT_SOFT()).corner_radius(CornerRadius::same(16)).inner_margin(egui::Margin::same(14));
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(bold("Je compare les routes…", 16.0));
            ui.label(body(format!("{step}  ·  {secs} s"), 13.0));
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), Sense::hover());
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(3),
                pick(Color32::from_rgb(0xD9, 0xCE, 0xF3), Color32::from_rgb(0x3B, 0x30, 0x70)),
            );
            let t = (ui.input(|i| i.time) * 0.9).fract() as f32;
            let w = rect.width() * 0.3;
            let x = rect.left() + (rect.width() + w) * t - w;
            let bar = Rect::from_min_max(Pos2::new(x.max(rect.left()), rect.top()), Pos2::new((x + w).min(rect.right()), rect.bottom()));
            if bar.width() > 0.0 {
                ui.painter().rect_filled(bar, CornerRadius::same(3), ACCENT());
            }
        });
    }

    /* ------------------------------ carte ------------------------------ */

    fn map_ui(&mut self, ui: &mut egui::Ui) {
        let size = ui.available_size();
        let wide = size.x >= 760.0;
        self.panel_w = if wide { PANEL_W + 32.0 } else { 0.0 };
        self.fit_to_selection(size, wide);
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
            markers.push(([p.lat, p.lon], ACCENT(), ""));
        }
        if let Some(p) = &self.to.place {
            markers.push(([p.lat, p.lon], DANGER, ""));
        }
        let (response, rect) = self.map.show(ui, size, &overlays, &markers);
        if (response.secondary_clicked() || response.long_touched())
            && let Some(p) = response.interact_pointer_pos()
        {
            self.map_pick = Some(self.map.screen_to_latlon(rect, p));
        }
        let pick = self.map_pick;
        response.context_menu(|ui| {
            let Some(ll) = pick else { return };
            let ctx = ui.ctx().clone();
            if ui.button("Départ ici").clicked() {
                self.set_point(&ctx, Which::From, ll);
                ui.close();
            }
            if ui.button("Arrivée ici").clicked() {
                self.set_point(&ctx, Which::To, ll);
                ui.close();
            }
        });
        let ctx = ui.ctx().clone();
        if !show_routes {
            self.place_pins(ui.painter(), rect);
        }
        if self.screen != Screen::Plan {
            self.plan_entered = false;
            self.active = None;
        }
        // La carte passe sous les barres du système ; panneaux et boutons restent dans la zone libre.
        let rect = rect.intersect(ctx.content_rect());
        if self.pin_for.is_some() {
            self.pin_ui(&ctx, rect, wide);
            return;
        }
        if self.screen == Screen::Choice && !wide && self.sheet.snap == 0 {
            self.trip_card(&ctx, rect);
        }
        let hidden = self.panel(&ctx, rect, wide);
        self.map_controls(&ctx, rect, hidden, wide, show_routes);
    }

    /// Recadre la carte sur le trajet sélectionné, en laissant la place du panneau flottant.
    fn fit_to_selection(&mut self, size: Vec2, wide: bool) {
        if std::mem::take(&mut self.fit_pending)
            && self.screen == Screen::Choice
            && let Some(it) = self.items.get(self.selected)
        {
            let pad = if wide { Vec2::new(self.panel_w + 60.0, 60.0) } else { Vec2::new(50.0, size.y * 0.62) };
            self.map.fit(&it.points, size, pad);
            if wide {
                self.map.shift_px(Vec2::new(-self.panel_w / 2.0, 0.0));
            } else {
                self.map.shift_px(Vec2::new(0.0, size.y * 0.09));
            }
        }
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
            Some(n) => n.lock().unwrap_or_else(PoisonError::into_inner).night_context(),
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
    /// Retour (bouton système Android, Échap) : remonte d'un cran. Faux à la racine, où le système quitte l'appli.
    fn back(&mut self) -> bool {
        if self.nav.is_some() {
            return true; // pendant le guidage, on quitte par « Sortir de la route »
        }
        if self.pin_for.take().is_some() {
            return true;
        }
        if self.screen == Screen::Plan {
            self.assign = None;
        }
        if self.active.take().is_some() {
            return true;
        }
        let to = match self.screen {
            Screen::Home => return false,
            Screen::Plan | Screen::Menu | Screen::Settings | Screen::Bilan => Screen::Home,
            Screen::Garage => Screen::Menu,
            Screen::Choice => Screen::Plan,
            Screen::History => Screen::Menu,
            Screen::Detail => Screen::Choice,
        };
        self.screen = to;
        true
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let (go_back, escape) = ctx.input(|i| (i.key_pressed(egui::Key::BrowserBack), i.key_pressed(egui::Key::Escape)));
        if go_back || escape {
            let handled = self.back();
            if go_back && !handled {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        let wants = ctx.egui_wants_keyboard_input();
        if wants != self.keyboard_up {
            self.keyboard_up = wants;
            platform::keyboard(wants);
        }
        self.poll(&ctx);
        self.update_appearance(&ctx);
        self.updater.poll();
        self.updater.auto(&ctx, self.store.auto_update);
        if let Some(nav) = self.nav.clone() {
            let mut n = nav.lock().unwrap_or_else(PoisonError::into_inner);
            let mut act = None;
            let (backend, profile) = (self.backend.clone(), self.profile.clone());
            egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
                n.danger_on = self.store.danger_zones;
                n.view_3d = self.store.view_3d;
                act = n.ui(ui, &mut self.map, &backend, &profile, &mut self.mascot, &self.store);
            });
            if n.arrived() && !n.recorded && n.is_real() {
                n.recorded = true;
                n.reward = self.store.record_trip(n.trip());
            }
            drop(n);
            match act {
                Some(NavAct::CancelReroute) => self.abort.abort(),
                Some(NavAct::ToggleVoice) => self.profile.voice = !self.profile.voice,
                Some(NavAct::ToggleRadars) => self.store.danger_zones = !self.store.danger_zones,
                Some(NavAct::Toggle3d) => self.store.view_3d = !self.store.view_3d,
                _ => {}
            }
            if act.is_some() {
                self.store.profile = self.profile.clone();
                self.store.save();
            }
            if act == Some(NavAct::Quit) {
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

const GRAY_ROUTE: Color32 = Color32::from_rgb(0x8D, 0x95, 0xA4);

use egui::FontFamily;
use theme::{bold_family, xbold_family};

/// Portions de la route touchées par les mesures de trafic encore valides, prêtes à tracer.
fn jam_lines(r: &Route) -> Vec<(Vec<LatLon>, bool)> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_millis() as f64);
    let obs = crate::traffic::lock().snapshot(now);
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
