//! Guidage : position simulée le long du trajet, calage, manœuvres, recalcul hors trajet, bandeau.

use crate::engine::Backend;
use crate::mascot::Mascot;
use crate::platform::{self, GpsState};
use crate::store::{Reward, Store};
use crate::theme::{self, *};
use egui::{Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use hc_core::build::bearing;
use hc_core::nav::{Fix, Guidance, Matcher, SpeedState, demo_speed, guidance, live_cost, road_rows, speed_advice, step_rows};
use hc_core::planner::PlanError;
use hc_core::profile::Profile;
use hc_core::reroute::{RerouteContext, Rerouted};
use hc_core::rewards::Mode;
use hc_core::route::Route;
use hc_core::voice::{self, Announced};
use hc_map::{LatLon, MapView, Overlay};
use serde_json::{Value, json};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

mod hud;
use hud::Layout;
pub use hud::{Act, Panel};

/// Sans image depuis ce délai, l'écran est considéré comme endormi (en guidage il se dessine au moins 4 fois par seconde).
const UI_ASLEEP: Duration = Duration::from_millis(1500);

const BLUE: Color32 = Color32::from_rgb(0x1f, 0x5f, 0xff);

/// Ce que l'utilisateur voulait en lançant le guidage (pour recalculer dans le même esprit).
#[derive(Clone, Copy, PartialEq)]
pub enum Intent {
    Fast,
    Eco,
    Compromise,
}

pub struct NavSession {
    /// Zones de contrôle possibles du trajet (radars fixes publiés) et celle qui concerne la position.
    zones: Vec<hc_core::danger::Zone>,
    danger: Option<hc_core::danger::Notice>,
    pub danger_on: bool,
    /// Vue 3D inclinée (réglage) et inclinaison actuelle (rad), qui suit la cible en douceur.
    pub view_3d: bool,
    pitch: f32,
    fix_accuracy: f64,
    fix_off_route: f64,
    /// Trace GPS enregistrée (guidage sur position réelle seulement).
    recorder: Option<crate::recorder::Recorder>,
    pub title: String,
    pub color: Color32,
    route: Route,
    points: Vec<LatLon>,
    to: Value,
    intent: Intent,
    matcher: Matcher,
    /// Progression du véhicule simulé (m) et vitesse moyenne du trajet (m/s).
    sim_progress: f64,
    avg_speed: f64,
    pub speed_mult: f64,
    pub paused: bool,
    /// Décalage latéral simulé (m) pour essayer le recalcul.
    deviate: f64,
    virtual_ms: f64,
    last_frame: Option<Instant>,
    pos: LatLon,
    heading: f64,
    matched: Option<f64>,
    lost_since_ms: Option<f64>,
    g: Guidance,
    rerouting: Option<Receiver<Result<Rerouted, PlanError>>>,
    /// « Annuler » demandé pendant le recalcul en cours.
    cancelling: bool,
    note: Option<(String, Instant)>,
    zoom: f64,
    /// Vitesse courante de la démo (km/h) : suit le conseil du tronçon.
    cur_kmh: f64,
    /// Caméra libre (l'utilisateur a déplacé la carte) ; sinon la vue suit le véhicule.
    free: bool,
    /// Zoom automatique selon la vitesse ; coupé dès que l'utilisateur zoome.
    auto_zoom: bool,
    panel: Panel,
    /// Distance de départ vers la manœuvre en cours (barre d'avancée) et son texte.
    leg: f64,
    leg_text: String,
    /// Mode demandé en route : adopté seulement si le recalcul aboutit.
    pending_mode: Option<(Intent, &'static str)>,
    /// Stratégie de la route suivie, pour recalculer dans le même esprit.
    pub strategy: Option<serde_json::Map<String, Value>>,
    /// Ce que l'arrivée a rapporté (vraie navigation seulement), et déroulé du bilan.
    pub reward: Option<Reward>,
    arrived_at: Option<Instant>,
    skip_show: bool,
    clock: Instant,
    planned_s: f64,
    price: f64,
    /// Gain estimé face au Rapide (€), s'il est connu.
    pub saving: Option<f64>,
    pub origin_label: String,
    /// Le trajet terminé est déjà dans le bilan.
    pub recorded: bool,
    started_at: String,
    /// Position réelle (GPS de la plateforme) plutôt que simulée.
    gps: bool,
    announced: Announced,
    voice_on: bool,
    voice_warned: bool,
    last_fix: Option<Instant>,
    gps_lost: bool,
    started_voice: bool,
    arrived_voice: bool,
    /// Dernière image dessinée : au-delà d'un instant, `watch` fait avancer le guidage à la place de l'écran.
    last_ui: Instant,
    /// Heure et durée réelles à l'arrivée (l'écran peut n'être rouvert que bien plus tard).
    finished: Option<(String, f64)>,
}

impl NavSession {
    pub fn new(route: Route, title: String, color: Color32, to: Value, intent: Intent, gps: bool) -> Self {
        if gps && let Some(l) = platform::location() {
            l.start();
            l.guidance(true);
        }
        let points = route.coordinates().to_vec();
        let avg = if route.seconds > 0.0 { route.cumulative().last().copied().unwrap_or(0.0) / route.seconds } else { 15.0 };
        let planned_s = route.seconds;
        let pos = points.first().copied().unwrap_or([0.0, 0.0]);
        let g = guidance(&route, 0.0);
        let heading = if points.len() > 1 { bearing(points[0], points[1]) } else { 0.0 };
        Self {
            zones: hc_core::danger::prepare(&route),
            danger: None,
            danger_on: true,
            view_3d: true,
            pitch: 0.0,
            fix_accuracy: 5.0,
            fix_off_route: 0.0,
            recorder: gps.then(|| crate::recorder::Recorder::new(crate::store::data_dir().join("traces"))),
            title,
            color,
            route,
            points,
            to,
            intent,
            matcher: Matcher::default(),
            sim_progress: 0.0,
            avg_speed: avg,
            speed_mult: std::env::var("HC_NAVSPEED").ok().and_then(|v| v.parse().ok()).unwrap_or(4.0),
            paused: false,
            deviate: 0.0,
            virtual_ms: 1.0e9,
            last_frame: None,
            pos,
            heading,
            matched: if gps { None } else { Some(0.0) },
            lost_since_ms: None,
            g,
            rerouting: None,
            cancelling: false,
            note: None,
            zoom: 16.0,
            cur_kmh: 0.0,
            free: false,
            auto_zoom: true,
            // `HC_NAVPANEL` ouvre un panneau au lancement (captures d'écran).
            panel: match std::env::var("HC_NAVPANEL").as_deref() {
                Ok("1") => Panel::Steps,
                Ok("2") => Panel::Tolls,
                Ok("3") => Panel::Menu,
                _ => Panel::None,
            },
            leg: 0.0,
            leg_text: String::new(),
            pending_mode: None,
            strategy: None,
            reward: None,
            arrived_at: None,
            skip_show: false,
            clock: Instant::now(),
            planned_s,
            price: 1.75,
            gps,
            announced: Announced::default(),
            voice_on: true,
            voice_warned: false,
            last_fix: None,
            gps_lost: false,
            started_voice: false,
            arrived_voice: false,
            last_ui: Instant::now(),
            finished: None,
            saving: None,
            origin_label: String::new(),
            recorded: false,
            started_at: chrono::Local::now().to_rfc3339(),
        }
    }

    /// Garde le guidage vivant quand l'écran ne se dessine plus (autre application devant, écran éteint) : calage,
    /// annonces et recalcul continuent. Le fil s'arrête avec la session.
    pub fn watch(nav: &Arc<Mutex<Self>>, ctx: &egui::Context, backend: &Arc<Mutex<Backend>>, profile: &Profile) {
        let (weak, ctx, backend, profile) = (Arc::downgrade(nav), ctx.clone(), backend.clone(), profile.clone());
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_millis(500));
                let Some(nav) = weak.upgrade() else { break };
                let mut n = nav.lock().unwrap_or_else(PoisonError::into_inner);
                if n.gps && n.last_ui.elapsed() > UI_ASLEEP {
                    n.step(&ctx, &backend, &profile);
                }
            }
        });
    }

    /// Vraie navigation GPS (les démos simulées ne comptent pas dans le bilan).
    pub fn is_real(&self) -> bool {
        self.gps
    }

    pub fn arrived(&self) -> bool {
        self.g.arrived
    }

    /// Trajet terminé, pour le bilan.
    pub fn trip(&self) -> crate::store::Trip {
        let s = |k: &str| self.to.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let f = |k: &str| self.to.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        let dest = s("label");
        crate::store::Trip {
            id: self.started_at.clone(),
            at: self.finished.as_ref().map_or_else(|| chrono::Local::now().to_rfc3339(), |f| f.0.clone()),
            label: format!("{} → {}", if self.origin_label.is_empty() { "Départ" } else { &self.origin_label }, dest),
            destination: crate::store::Saved { label: dest, lat: f("lat"), lon: f("lon"), at: String::new() },
            km: self.route.km,
            saving: self.saving.unwrap_or(0.0),
            saving_available: self.saving.is_some(),
            mode: match self.intent {
                Intent::Fast => Mode::Fast,
                Intent::Compromise => Mode::Compromise,
                Intent::Eco if self.route.plan.extreme => Mode::Extreme,
                Intent::Eco => Mode::Eco,
            },
            planned_s: self.planned_s,
            actual_s: self.finished.as_ref().map_or_else(|| self.clock.elapsed().as_secs_f64(), |f| f.1),
        }
    }

    fn set_route(&mut self, route: Route) {
        self.points = route.coordinates().to_vec();
        self.avg_speed = if route.seconds > 0.0 { route.cumulative().last().copied().unwrap_or(0.0) / route.seconds } else { 15.0 };
        self.g = guidance(&route, 0.0);
        self.zones = hc_core::danger::prepare(&route);
        self.route = route;
        self.matcher.reset();
        self.announced.clear();
        self.sim_progress = 0.0;
        self.deviate = 0.0;
        self.lost_since_ms = None;
        self.matched = Some(0.0);
    }

    /// Avance la simulation d'un pas, calage, détection d'écart, recalcul. Renvoie `true` à l'arrivée.
    fn step(&mut self, ctx: &egui::Context, backend: &Arc<Mutex<Backend>>, profile: &Profile) {
        let now = Instant::now();
        let dt = self.last_frame.map_or(0.0, |t| now.duration_since(t).as_secs_f64()).min(1.0);
        self.last_frame = Some(now);
        let reply = self.rerouting.as_ref().map(|rx| rx.try_recv());
        if let Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) = reply {
            // Le fil de recalcul est mort : sans cela, plus aucun recalcul ne serait jamais lancé.
            self.rerouting = None;
            self.note = Some(("Recalcul interrompu".into(), Instant::now()));
        } else if let Some(Ok(r)) = reply {
            self.rerouting = None;
            match r {
                Ok(out) => {
                    self.note = Some(("Nouvel itinéraire calculé".into(), Instant::now()));
                    if let Some((intent, name)) = self.pending_mode.take() {
                        (self.intent, self.title) = (intent, name.to_string());
                        self.color = match intent {
                            Intent::Eco => ECO(),
                            Intent::Compromise => COMP(),
                            Intent::Fast => FAST(),
                        };
                        // Le gain annoncé valait pour l'ancienne route : on ne l'invente pas pour la nouvelle.
                        self.saving = None;
                    }
                    self.strategy = out.routing_strategy;
                    self.set_route(out.route);
                    self.say("recalculated");
                }
                Err(e) => {
                    self.pending_mode = None;
                    // Le message du moteur est technique, parfois en anglais : il va au journal, pas à l'écran.
                    let text = if e.cancelled || self.cancelling {
                        "Recalcul annulé. Je garde ton trajet."
                    } else {
                        eprintln!("recalcul impossible : {}", e.message);
                        "Recalcul impossible. Je garde ton trajet."
                    };
                    self.note = Some((text.into(), Instant::now()));
                }
            }
        }
        if !self.started_voice {
            self.started_voice = true;
            self.say(if self.gps { "start" } else { "demo" });
        }
        if self.gps {
            self.step_gps(ctx, backend, profile);
            return;
        }
        if self.paused || self.g.arrived {
            return;
        }
        let total = self.g.total;
        self.cur_kmh = demo_speed(&self.route, self.sim_progress);
        self.sim_progress = (self.sim_progress + self.cur_kmh / 3.6 * self.speed_mult * dt).min(total);
        self.virtual_ms += dt * self.speed_mult * 1000.0;
        let on_route = self.route.geom.point_at(self.sim_progress);
        let ahead = self.route.geom.point_at((self.sim_progress + 5.0).min(total));
        let h = if hc_core::geo::distance(on_route, ahead) > 0.2 { bearing(on_route, ahead) } else { self.heading };
        // Décalage latéral (sortie de route simulée) : perpendiculaire à gauche du cap.
        let side = (h - 90.0).to_radians();
        let k = self.deviate / 111_320.0;
        let p = [on_route[0] + k * side.cos(), on_route[1] + k * side.sin() / on_route[0].to_radians().cos()];
        let fix = Fix { lat: p[0], lon: p[1], accuracy: 5.0, speed: self.cur_kmh, bearing: Some(h), time_ms: self.virtual_ms };
        self.pos = p;
        self.heading = h;
        match self.matcher.match_fix(&self.route, &fix, Some(h)) {
            Some(m) => {
                self.matched = Some(m.progress);
                self.lost_since_ms = None;
                self.g = guidance(&self.route, m.progress);
                self.announce();
            }
            None => {
                self.matched = None;
                let since = *self.lost_since_ms.get_or_insert(self.virtual_ms);
                if self.virtual_ms - since >= 4000.0 && self.rerouting.is_none() {
                    self.start_reroute(ctx, backend, profile);
                }
            }
        }
        ctx.request_repaint();
    }

    /// Joue un clip si la voix est active ; prévient une fois si la lecture est impossible.
    fn say(&mut self, id: &str) {
        if self.voice_on && !platform::play(id) && !self.voice_warned {
            self.voice_warned = true;
            self.note = Some(("Annonce audio indisponible. Le guidage visuel reste actif.".into(), Instant::now()));
        }
    }

    /// Annonce vocale de la prochaine manœuvre (`HCGuidanceVoice.cue`), et de l'arrivée.
    fn announce(&mut self) {
        if self.g.arrived {
            if !std::mem::replace(&mut self.arrived_voice, true) {
                self.say("arrive");
                self.finished = Some((chrono::Local::now().to_rfc3339(), self.clock.elapsed().as_secs_f64()));
                if self.gps {
                    // Écrit tout de suite : si le système ferme l'application avant qu'on y revienne, le trajet compte.
                    crate::store::keep_arrival(&self.trip());
                    if let Some(l) = platform::location() {
                        l.stop();
                        l.guidance(false);
                    }
                }
            }
            return;
        }
        let cum = self.route.cumulative();
        let steps = &self.route.steps;
        if steps.is_empty() {
            return;
        }
        let mut current = 0;
        for (i, st) in steps.iter().enumerate() {
            if cum.get(st.begin).is_some_and(|&c| c <= self.g.progress + 8.0) {
                current = i;
            } else {
                break;
            }
        }
        let next = (current + 1).min(steps.len() - 1);
        let st = &steps[next];
        let Some(&at) = cum.get(st.begin) else { return };
        let distance = (at - self.g.progress).max(0.0);
        let cue = voice::cue(st.kind, st.exit, &st.instruction, distance, self.cur_kmh, next, &mut self.announced);
        if let Some(c) = cue {
            self.say(&c.id);
        }
    }

    /// Position réelle : dernier point GPS, calage sur le trajet, perte/retour du signal.
    fn step_gps(&mut self, ctx: &egui::Context, backend: &Arc<Mutex<Backend>>, profile: &Profile) {
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
        if self.g.arrived {
            return;
        }
        if let Some(fix) = platform::location().and_then(|l| l.take_fix()) {
            self.last_fix = Some(Instant::now());
            if let Some(r) = &mut self.recorder {
                r.append(&fix);
            }
            if std::mem::take(&mut self.gps_lost) {
                self.say("gps_found");
            }
            self.pos = [fix.lat, fix.lon];
            self.cur_kmh = fix.speed.max(0.0);
            self.virtual_ms = fix.time_ms;
            // Le cap GPS n'est fiable qu'en mouvement ; à l'arrêt on garde le dernier.
            let moving = fix.speed > 3.0;
            if let Some(b) = fix.bearing.filter(|_| moving) {
                self.heading = b;
            }
            let heading = if moving { fix.bearing } else { None };
            self.fix_accuracy = fix.accuracy;
            match self.matcher.match_fix(&self.route, &fix, heading) {
                Some(m) => {
                    self.fix_off_route = m.meters;
                    self.matched = Some(m.progress);
                    self.lost_since_ms = None;
                    self.g = guidance(&self.route, m.progress);
                    self.announce();
                }
                None => {
                    self.matched = None;
                    // Précision trop faible : ce n'est pas une sortie de route.
                    if fix.accuracy <= 50.0 {
                        let since = *self.lost_since_ms.get_or_insert(fix.time_ms);
                        if fix.time_ms - since >= 4000.0 && self.rerouting.is_none() {
                            self.start_reroute(ctx, backend, profile);
                        }
                    }
                }
            }
        } else if let Some(t) = self.last_fix
            && t.elapsed().as_secs() >= 8
            && !self.gps_lost
        {
            self.gps_lost = true;
            self.say("gps_lost");
        }
    }

    fn start_reroute(&mut self, ctx: &egui::Context, backend: &Arc<Mutex<Backend>>, profile: &Profile) {
        let (tx, rx) = channel();
        self.rerouting = Some(rx);
        self.cancelling = false;
        self.note = Some(("Recalcul de l'itinéraire…".into(), Instant::now()));
        let from = json!({ "lat": self.pos[0], "lon": self.pos[1], "label": "Position" });
        let (to, route, progress, heading, intent) =
            (self.to.clone(), self.route.clone(), self.g.progress, self.heading, self.pending_mode.map_or(self.intent, |m| m.0));
        let (backend, mut profile, ctx) = (backend.clone(), profile.clone(), ctx.clone());
        profile.extreme = false;
        let keep = self.pending_mode.is_none();
        let strategy = self.strategy.clone().filter(|_| keep);
        std::thread::spawn(move || {
            let mut guard = backend.lock().unwrap();
            let Backend { native, planner } = &mut *guard;
            let context = RerouteContext { route: &route, progress, keep, compromise_choice: None };
            let mode = if intent == Intent::Compromise { "compromise" } else { "eco" };
            let mut shared = crate::traffic::SharedTraffic;
            let traffic: Option<&mut dyn hc_core::planner::Traffic> =
                if hc_core::planner::Traffic::enabled(&shared) { Some(&mut shared) } else { None };
            let r = planner.reroute(
                native,
                traffic,
                &from,
                &to,
                &profile,
                intent == Intent::Fast,
                Some(heading),
                mode,
                strategy.as_ref(),
                Some(&context),
            );
            let _ = tx.send(r);
            ctx.request_repaint();
        });
    }

    /// Position du véhicule et vrai s'il est dans un tunnel (pour le thème nuit).
    pub fn night_context(&self) -> (LatLon, bool) {
        let p = self.g.progress;
        let tunnel = self.route.speed_limits.iter().any(|s| p >= s.from && p < s.to && s.tunnel);
        (self.pos, tunnel)
    }

    /// Dessine la carte suiveuse et tout l'écran de guidage ; renvoie l'action demandée à l'application.
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        map: &mut MapView,
        backend: &Arc<Mutex<Backend>>,
        profile: &Profile,
        mascot: &mut Mascot,
        store: &Store,
    ) -> Option<Act> {
        let ctx = ui.ctx().clone();
        self.last_ui = Instant::now();
        self.price = profile.price;
        self.voice_on = profile.voice;
        self.step(&ctx, backend, profile);
        self.danger = if self.danger_on && !self.g.arrived && !self.gps_lost && (!self.gps || self.matched.is_some()) {
            hc_core::danger::current(&self.zones, self.fix_accuracy, 0.0, self.g.progress, self.fix_off_route)
        } else {
            None
        };
        let size = ui.available_size();
        self.camera(&ctx, map, size);
        let rect = self.draw_map(ui, map, size);
        let g = self.g.clone();
        let painter = ui.painter_at(rect);
        self.draw_turn(&painter, rect, map, &g);
        self.draw_puck(&painter, map.project(rect, self.pos));
        // Bandeaux et boutons hors des barres du système ; la carte, elle, occupe tout l'écran.
        let rect = rect.intersect(ctx.content_rect());
        let w = if rect.width() < 560.0 { rect.width() - 20.0 } else { 430.0 };
        let l = Layout {
            rect,
            top: Rect::from_min_size(rect.min + Vec2::splat(10.0), Vec2::new(w, 134.0)),
            card: Rect::from_min_size(Pos2::new(rect.left() + 10.0, rect.bottom() - 90.0), Vec2::new(w, 80.0)),
        };
        let voice = self.draw_banner(ui, &l, &g);
        self.draw_notes(&painter, &l);
        self.draw_speed(&painter, &l, &g);
        self.draw_bottom(ui, &l, &g);
        let view = self.draw_buttons(ui, map, &l);
        let (act, show) = self.draw_panel(&ctx, &l, backend, profile);
        if let Some(point) = show {
            self.free = true;
            map.rotation = 0.0;
            map.set_view(point, map.zoom.max(15.0));
        }
        if self.draw_arrival(&ctx, rect, mascot, store) {
            return Some(Act::Quit);
        }
        voice.or(view).or(act)
    }

    /// Vitesse de croisière affichée (réelle en GPS ou en démo qui roule, sinon la moyenne du trajet).
    fn cruise_kmh(&self) -> f64 {
        if self.gps || self.cur_kmh > 0.0 { self.cur_kmh } else { self.avg_speed * 3.6 }
    }

    /// Caméra : zoom selon la vitesse, inclinaison en suivi, véhicule dans le tiers bas de l'écran.
    fn camera(&mut self, ctx: &egui::Context, map: &mut MapView, size: Vec2) {
        // Zoom selon la vitesse, lissé ; véhicule dans le tiers bas de l'écran.
        let kmh = self.cruise_kmh();
        if self.auto_zoom && !self.free {
            let want = (17.3 - kmh / 55.0).clamp(14.6, 17.4);
            self.zoom += (want - self.zoom) * 0.05;
        }
        map.locked = false;
        // Caméra inclinée en suivi ; à plat dès qu'on déplace la carte à la main.
        let target = if self.view_3d && !self.free { PITCH } else { 0.0 };
        self.pitch += (target - self.pitch) * 0.08;
        if (target - self.pitch).abs() < 0.002 {
            self.pitch = target;
        } else {
            ctx.request_repaint();
        }
        map.tilt = self.pitch;
        if !self.free {
            map.zoom = self.zoom;
            // Incliné, le véhicule se tient plus bas pour montrer la route devant.
            // Jamais sous la carte du bas ni la pastille de vitesse.
            let low = f64::from(size.y) * (0.2 + 0.28 * f64::from(self.pitch.sin()));
            let bar = f64::from(ctx.viewport_rect().bottom() - ctx.content_rect().bottom());
            map.follow(self.pos, self.heading, low.min(f64::from(size.y) / 2.0 - 190.0 - bar).max(0.0));
        }
    }

    /// Carte, tracé parcouru/à venir, destination, zones radar et véhicule ; renvoie le rectangle de la carte.
    fn draw_map(&mut self, ui: &mut egui::Ui, map: &mut MapView, size: Vec2) -> Rect {
        let done_idx = self.route.geom.cumulative.partition_point(|&c| c <= self.g.progress).min(self.points.len());
        let (behind, ahead) = self.points.split_at(done_idx.saturating_sub(1).min(self.points.len()));
        let overlays = [
            Overlay { points: behind, color: Color32::from_rgb(0xA8, 0xA3, 0xC0), width: 8.0, selected: false },
            Overlay { points: ahead, color: BLUE, width: 9.0, selected: true },
        ];
        let dest = self.points.last().copied();
        let mut markers: Vec<(LatLon, Color32, &str)> = dest.map(|d| vec![(d, DANGER, "")]).unwrap_or_default();
        if self.danger_on {
            markers.extend(
                self.zones
                    .iter()
                    .filter(|z| z.to > self.g.progress)
                    .map(|z| (self.route.geom.point_at(z.from.max(self.g.progress)), COMP(), "")),
            );
        }
        let (resp, rect) = map.show(ui, size, &overlays, &markers);
        if !self.free && resp.dragged() {
            self.free = true;
            map.rotation = 0.0;
        }
        if (map.zoom - self.zoom).abs() > 1e-6 {
            self.zoom = map.zoom;
            self.auto_zoom = false;
        }
        rect
    }
}

fn road_label(class: &str) -> String {
    match class {
        "motorway" => "Autoroute",
        "trunk" => "Voie rapide",
        "primary" => "Route nationale",
        "secondary" | "tertiary" => "Route départementale",
        "residential" | "living_street" => "Rue",
        _ => "",
    }
    .to_string()
}

/// Inclinaison de la caméra en guidage (45°).
const PITCH: f32 = std::f32::consts::FRAC_PI_4;

fn duration(seconds: f64) -> String {
    let m = (seconds / 60.0).round() as i64;
    if m >= 60 { format!("{} h {:02}", m / 60, m % 60) } else { format!("{m} min") }
}

fn fmt_distance(m: f64) -> String {
    if m >= 1000.0 {
        format!("{:.1} km", m / 1000.0).replace('.', ",")
    } else {
        let step = if m >= 200.0 { 50.0 } else { 10.0 };
        format!("{:.0} m", (m / step).round() * step)
    }
}

/// Pictogramme de manœuvre dessiné au pinceau (types BRouter convertis par `build::route`).
fn draw_maneuver(p: &egui::Painter, c: Pos2, kind: i32, color: Color32, k: f32) {
    let angle: f64 = match kind {
        15 | 21 => -90.0,
        14 => -45.0,
        16 => -135.0,
        10 | 20 => 90.0,
        9 => 45.0,
        11 => 135.0,
        24 => -30.0,
        23 => 30.0,
        12 | 13 => 180.0,
        _ => 0.0,
    };
    if kind == 4 {
        p.circle_filled(c, 20.0 * k, color);
        p.text(c, Align2::CENTER_CENTER, "⚑", FontId::proportional(22.0 * k), BANNER());
        return;
    }
    if matches!(kind, 26 | 27) {
        p.circle_stroke(c + Vec2::new(0.0, 6.0 * k), 12.0 * k, Stroke::new(4.0 * k, color));
    }
    // La flèche part du bas : on la recentre selon le côté où elle tourne.
    let c = c + Vec2::new(-13.0 * k * (angle.to_radians().sin() as f32), 0.0);
    // Flèche qui monte puis tourne de `angle` : tige verticale, pointe orientée.
    let scale = k;
    let rot = |v: Vec2, a: f64| {
        let (s, k) = (a.to_radians().sin() as f32, a.to_radians().cos() as f32);
        Vec2::new(v.x * k - v.y * s, v.x * s + v.y * k) * scale
    };
    let knee = c + Vec2::new(0.0, 4.0 * scale);
    let start = c + Vec2::new(0.0, 24.0 * scale);
    let tip = knee + rot(Vec2::new(0.0, -22.0), angle);
    p.line_segment([start, knee], Stroke::new(7.0 * scale, color));
    p.line_segment([knee, tip], Stroke::new(7.0 * scale, color));
    let head = [tip + rot(Vec2::new(0.0, -11.0), angle), tip + rot(Vec2::new(-11.0, 2.0), angle), tip + rot(Vec2::new(11.0, 2.0), angle)];
    p.add(Shape::convex_polygon(head.to_vec(), color, Stroke::NONE));
}

impl Drop for NavSession {
    fn drop(&mut self) {
        if self.gps
            && let Some(l) = platform::location()
        {
            l.stop();
            l.guidance(false);
        }
        platform::stop_audio();
        // Fin du guidage (arrivée ou sortie) : la trace GPS est enregistrée en GPX.
        if let Some(r) = &mut self.recorder {
            r.finish();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hc_core::nav::Fix;
    use std::sync::atomic::{AtomicBool, Ordering};

    static STEPS: Mutex<Vec<Fix>> = Mutex::new(Vec::new());
    static SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());
    static SERVICE: AtomicBool = AtomicBool::new(false);

    struct FakeGps;
    impl platform::LocationSource for FakeGps {
        fn start(&self) {}
        fn stop(&self) {}
        fn guidance(&self, on: bool) {
            SERVICE.store(on, Ordering::Relaxed);
        }
        fn take_fix(&self) -> Option<Fix> {
            STEPS.lock().unwrap().pop()
        }
        fn state(&self) -> GpsState {
            GpsState::Active
        }
    }
    struct FakeVoice;
    impl platform::AudioSink for FakeVoice {
        fn play(&self, id: &str, _: &'static [u8]) -> bool {
            SAID.lock().unwrap().push(id.to_string());
            true
        }
        fn stop(&self) {}
    }

    /// Écran jamais dessiné : le fil de garde suit le GPS, parle, arrive et garde le trajet sur disque.
    #[test]
    fn guidance_goes_on_without_a_screen() {
        let dir = std::env::temp_dir().join(format!("hc-nav-{}", std::process::id()));
        // SAFETY: seul essai de ce module, et les autres ne lisent `HC_DATA` que pour trouver leur dossier.
        unsafe { std::env::set_var("HC_DATA", &dir) };
        platform::set_location(Box::new(FakeGps));
        platform::set_audio(Box::new(FakeVoice));
        // 400 m plein nord, un point tous les 50 m, le premier relevé au bout de la pile.
        let line: Vec<LatLon> = (0..=8).map(|i| [43.3 + f64::from(i) * 50.0 / 111_320.0, -0.37]).collect();
        let route = Route { geom: hc_core::geo::Geometry::new(line.clone()), seconds: 30.0, km: 0.4, ..Route::default() };
        *STEPS.lock().unwrap() = (0..line.len())
            .rev()
            .map(|i| Fix {
                lat: line[i][0],
                lon: line[i][1],
                accuracy: 5.0,
                speed: 40.0,
                bearing: Some(0.0),
                time_ms: 1.0e9 + i as f64 * 4500.0,
            })
            .collect();
        let backend = Arc::new(Mutex::new(Backend {
            native: crate::engine::EngineNative::new(dir.clone()),
            planner: hc_core::planner::Planner::default(),
        }));
        let to = json!({ "label": "B", "lat": line[8][0], "lon": line[8][1] });
        let nav = Arc::new(Mutex::new(NavSession::new(route, "Éco".into(), BLUE, to, Intent::Eco, true)));
        assert!(SERVICE.load(Ordering::Relaxed), "service de premier plan demandé");
        NavSession::watch(&nav, &egui::Context::default(), &backend, &Profile::default());
        let begun = Instant::now();
        while !nav.lock().unwrap().arrived() && begun.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(100));
        }
        let said = SAID.lock().unwrap().clone();
        assert!(nav.lock().unwrap().arrived(), "arrivée sans écran ; dit : {said:?}");
        assert!(said.contains(&"start".to_string()) && said.contains(&"arrive".to_string()), "{said:?}");
        assert!(!SERVICE.load(Ordering::Relaxed), "service arrêté à l'arrivée");
        assert!(dir.join("arrivee.json").exists());
        let store = Store::load();
        assert_eq!(store.completed.len(), 1);
        assert!(!dir.join("arrivee.json").exists(), "gardée une seule fois");
        drop(nav);
        let _ = std::fs::remove_dir_all(dir);
    }
}
