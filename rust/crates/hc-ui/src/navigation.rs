//! Guidage : position simulée le long du trajet, calage, manœuvres, recalcul hors trajet, bandeau.

use crate::engine::Backend;
use crate::icons;
use crate::platform::{self, GpsState};
use crate::theme::{self, *};
use egui::{Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use hc_core::build::bearing;
use hc_core::nav::{Fix, Guidance, Matcher, SpeedState, demo_speed, guidance, live_cost, road_rows, speed_advice, step_rows};
use hc_core::planner::PlanError;
use hc_core::profile::Profile;
use hc_core::reroute::{RerouteContext, Rerouted};
use hc_core::route::Route;
use hc_core::voice::{self, Announced};
use hc_map::{LatLon, MapView, Overlay};
use serde_json::{Value, json};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Instant;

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
    /// Bilan du mois affiché sur la carte d'arrivée (mis à jour par l'application).
    pub month_line: String,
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
    note: Option<(String, Instant)>,
    zoom: f64,
    controls_open: bool,
    /// Vitesse courante de la démo (km/h) : suit le conseil du tronçon.
    cur_kmh: f64,
    /// Caméra libre (l'utilisateur a déplacé la carte) ; sinon la vue suit le véhicule.
    free: bool,
    /// Zoom automatique selon la vitesse ; coupé dès que l'utilisateur zoome.
    auto_zoom: bool,
    /// Panneau « Le trajet » : 0 fermé, 1 étapes, 2 routes.
    panel: u8,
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
}

impl NavSession {
    pub fn new(route: Route, title: String, color: Color32, to: Value, intent: Intent, gps: bool) -> Self {
        if gps && let Some(l) = platform::location() {
            l.start();
        }
        let points = route.coordinates().to_vec();
        let avg = if route.seconds > 0.0 { route.cumulative().last().copied().unwrap_or(0.0) / route.seconds } else { 15.0 };
        let pos = points.first().copied().unwrap_or([0.0, 0.0]);
        let g = guidance(&route, 0.0);
        let heading = if points.len() > 1 { bearing(points[0], points[1]) } else { 0.0 };
        Self {
            zones: hc_core::danger::prepare(&route),
            danger: None,
            danger_on: true,
            view_3d: true,
            pitch: 0.0,
            month_line: String::new(),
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
            note: None,
            zoom: 16.0,
            controls_open: false,
            cur_kmh: 0.0,
            free: false,
            auto_zoom: true,
            panel: std::env::var("HC_NAVPANEL").ok().and_then(|v| v.parse().ok()).unwrap_or(0),
            price: 1.75,
            gps,
            announced: Announced::default(),
            voice_on: true,
            voice_warned: false,
            last_fix: None,
            gps_lost: false,
            started_voice: false,
            arrived_voice: false,
            saving: None,
            origin_label: String::new(),
            recorded: false,
            started_at: chrono::Local::now().to_rfc3339(),
        }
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
            at: chrono::Local::now().to_rfc3339(),
            label: format!("{} → {}", if self.origin_label.is_empty() { "Départ" } else { &self.origin_label }, dest),
            destination: crate::store::Saved { label: dest, lat: f("lat"), lon: f("lon"), at: String::new() },
            km: self.route.km,
            saving: self.saving.unwrap_or(0.0),
            saving_available: self.saving.is_some(),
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
                    self.set_route(out.route);
                    self.say("recalculated");
                }
                Err(e) => self.note = Some((format!("Recalcul impossible : {}", e.message), Instant::now())),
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
        self.note = Some(("Recalcul de l'itinéraire…".into(), Instant::now()));
        let from = json!({ "lat": self.pos[0], "lon": self.pos[1], "label": "Position" });
        let (to, route, progress, heading, intent) = (self.to.clone(), self.route.clone(), self.g.progress, self.heading, self.intent);
        let (backend, mut profile, ctx) = (backend.clone(), profile.clone(), ctx.clone());
        profile.extreme = false;
        std::thread::spawn(move || {
            let mut guard = backend.lock().unwrap();
            let Backend { native, planner } = &mut *guard;
            let context = RerouteContext { route: &route, progress, compromise_choice: None };
            let mode = if intent == Intent::Compromise { "compromise" } else { "eco" };
            let mut shared = crate::traffic::SharedTraffic;
            let traffic: Option<&mut dyn hc_core::planner::Traffic> =
                if hc_core::planner::Traffic::enabled(&shared) { Some(&mut shared) } else { None };
            let r =
                planner.reroute(native, traffic, &from, &to, &profile, intent == Intent::Fast, Some(heading), mode, None, Some(&context));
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

    /// Dessine la carte suiveuse, le bandeau de manœuvre et la carte du bas. Renvoie `true` pour quitter.
    pub fn ui(&mut self, ui: &mut egui::Ui, map: &mut MapView, backend: &Arc<Mutex<Backend>>, profile: &Profile) -> bool {
        let ctx = ui.ctx().clone();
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
        let painter = ui.painter_at(rect);
        let g = self.g.clone();
        let narrow = rect.width() < 560.0;
        let col_w = if narrow { rect.width() - 24.0 } else { 460.0 };
        let top = Rect::from_min_size(rect.min + Vec2::new(12.0, 12.0), Vec2::new(col_w, 124.0));
        let card_h = 132.0;
        let card = Rect::from_min_size(Pos2::new(rect.left() + 12.0, rect.bottom() - card_h - 12.0), Vec2::new(col_w, card_h));
        let l = Layout { rect, col_w, top, card };

        self.draw_banner(&painter, &l, &g);
        self.draw_danger_chip(&painter, &l);
        let quit = self.draw_bottom_card(ui, &painter, &l, &g);
        self.draw_speed_gauge(&painter, &l, &g);
        self.draw_sim_controls(&ctx, &l);
        self.draw_recenter(ui, &painter, &l);
        if self.panel != 0
            && let Some(pt) = self.trip_panel(&ctx, l.rect, l.col_w, l.card.top())
        {
            self.free = true;
            map.rotation = 0.0;
            map.set_view(pt, map.zoom.max(15.0));
        }
        self.draw_arrival(&painter, &l);
        quit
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
            map.follow(self.pos, self.heading, f64::from(size.y) * (0.2 + 0.28 * f64::from(self.pitch.sin())));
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
                    .map(|z| (self.route.geom.point_at(z.from.max(self.g.progress)), COMP, "")),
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
        let painter = ui.painter_at(rect);
        // Véhicule : flèche pointant vers le haut de l'écran (cap en haut).
        let c = map.project(rect, self.pos);
        painter.circle_filled(c + Vec2::new(0.0, 3.0), 20.0, Color32::from_black_alpha(35));
        let tri = vec![c + Vec2::new(0.0, -18.0), c + Vec2::new(14.0, 14.0), c + Vec2::new(0.0, 6.0), c + Vec2::new(-14.0, 14.0)];
        painter.add(Shape::convex_polygon(tri, BLUE, Stroke::new(3.0, Color32::WHITE)));
        rect
    }

    /// Bandeau de manœuvre : encre violette, passe en menthe quand la manœuvre est proche ; « puis… » et note.
    fn draw_banner(&mut self, painter: &Painter, l: &Layout, g: &Guidance) {
        let (rect, top) = (l.rect, l.top);
        // Bandeau de manœuvre : encre violette, passe en menthe quand la manœuvre est proche.
        let near = g.next.as_ref().is_some_and(|m| m.distance < 120.0);
        let (bg, fg, sub) = if near {
            (Color32::from_rgb(0x34, 0xD3, 0x99), BANNER, Color32::from_rgb(0x14, 0x53, 0x3C))
        } else {
            (BANNER, Color32::WHITE, BANNER_SUB)
        };
        painter.rect_filled(top.translate(Vec2::new(0.0, 5.0)), 24.0, Color32::from_black_alpha(40));
        painter.rect_filled(top, 24.0, bg);
        if !near {
            let right = Rect::from_min_max(Pos2::new(top.center().x, top.top()), top.max);
            painter.rect_filled(right, CornerRadius { nw: 0, sw: 0, ne: 24, se: 24 }, BANNER2.gamma_multiply(0.55));
        }
        if let Some(m) = &g.next {
            draw_maneuver(painter, top.min + Vec2::new(52.0, 52.0), m.kind, fg, 1.25);
            painter.text(
                top.min + Vec2::new(104.0, 14.0),
                Align2::LEFT_TOP,
                fmt_distance(m.distance),
                FontId::new(44.0, xbold_family()),
                fg,
            );
            let mut text = m.instruction.clone();
            if text.ends_with('.') {
                text.pop();
            }
            painter.text(top.min + Vec2::new(104.0, 66.0), Align2::LEFT_TOP, text, FontId::new(19.0, bold_family()), fg);
        }
        painter.line_segment([top.min + Vec2::new(20.0, 94.0), top.max - Vec2::new(20.0, 30.0)], Stroke::new(1.0, fg.gamma_multiply(0.18)));
        painter.text(top.min + Vec2::new(20.0, 108.0), Align2::LEFT_CENTER, self.status_label(), FontId::new(12.0, bold_family()), sub);
        if let Some(t) = &g.then {
            let r = Rect::from_min_size(top.left_bottom() + Vec2::new(14.0, 8.0), Vec2::new(190.0, 40.0));
            painter.rect_filled(r, 14.0, BANNER);
            painter.text(r.left_center() + Vec2::new(14.0, 0.0), Align2::LEFT_CENTER, "Puis", FontId::new(15.0, bold_family()), BANNER_SUB);
            draw_maneuver(painter, r.left_center() + Vec2::new(78.0, 0.0), t.kind, Color32::WHITE, 0.5);
            painter.text(
                r.right_center() - Vec2::new(14.0, 0.0),
                Align2::RIGHT_CENTER,
                fmt_distance((t.distance - g.next.as_ref().map_or(0.0, |n| n.distance)).max(0.0)),
                FontId::new(15.0, bold_family()),
                Color32::WHITE,
            );
        }
        // Note (recalcul…).
        if self.rerouting.is_none() && self.note.as_ref().is_some_and(|(_, t)| t.elapsed().as_secs() >= 6) {
            self.note = None;
        }
        if let Some((n, _)) = &self.note {
            let gl = painter.layout_no_wrap(n.clone(), FontId::new(14.0, bold_family()), Color32::WHITE);
            let r = Rect::from_center_size(Pos2::new(rect.center().x, top.bottom() + 66.0), Vec2::new(gl.size().x + 32.0, 34.0));
            painter.rect_filled(r, 17.0, COMP_INK);
            painter.galley(r.center() - gl.size() / 2.0, gl, Color32::WHITE);
        }
    }

    /// Puce « Radar » sous le bandeau, quand une zone de contrôle approche.
    fn draw_danger_chip(&self, painter: &Painter, l: &Layout) {
        let (top, col_w) = (l.top, l.col_w);
        if let Some(d) = self.danger {
            let text = format!("Radar · {}", hc_core::danger::label(&d));
            let sub = if d.approximate { "Localisation approximative" } else { "Contrôles possibles" };
            let r = Rect::from_min_size(
                Pos2::new(top.left() + 218.0, top.bottom() + 6.0),
                Vec2::new((col_w - 218.0).clamp(210.0, 260.0), 46.0),
            );
            painter.rect_filled(r.translate(Vec2::new(0.0, 3.0)), 16.0, Color32::from_black_alpha(40));
            painter.rect_filled(r, 16.0, if d.active { DANGER } else { COMP });
            icons::radar(painter, r.left_center() + Vec2::new(26.0, 0.0), 9.0, Color32::WHITE);
            let fg = if d.active { Color32::WHITE } else { BANNER };
            painter.text(r.left_top() + Vec2::new(50.0, 15.0), Align2::LEFT_CENTER, text, FontId::new(14.5, bold_family()), fg);
            painter.text(
                r.left_top() + Vec2::new(50.0, 33.0),
                Align2::LEFT_CENTER,
                sub,
                FontId::new(12.0, egui::FontFamily::Proportional),
                fg.gamma_multiply(0.85),
            );
        }
    }

    /// Carte du bas : arrivée, durée, distance, coût en direct, boutons, fermeture. `true` = quitter.
    fn draw_bottom_card(&mut self, ui: &mut egui::Ui, painter: &Painter, l: &Layout, g: &Guidance) -> bool {
        let card = l.card;
        let mut quit = false;
        painter.rect_filled(card.translate(Vec2::new(0.0, 5.0)), 26.0, Color32::from_black_alpha(36));
        painter.rect_filled(card, 26.0, SURFACE());
        let eta = chrono::Local::now() + chrono::Duration::seconds(g.remaining_s as i64);
        painter.text(
            card.min + Vec2::new(20.0, 16.0),
            Align2::LEFT_TOP,
            eta.format("%H:%M").to_string(),
            FontId::new(34.0, xbold_family()),
            TEXT(),
        );
        painter.text(
            card.min + Vec2::new(20.0, 58.0),
            Align2::LEFT_TOP,
            format!("{}  ·  {}", duration(g.remaining_s), format!("{:.1} km", g.remaining_m / 1000.0).replace('.', ",")),
            FontId::new(15.0, bold_family()),
            TEXT2(),
        );
        let cost = live_cost(&self.route, self.price, g.progress);
        let money = |v: f64| format!("{v:.2} €").replace('.', ",");
        painter.text(
            Pos2::new(card.min.x + 150.0, card.min.y + 30.0),
            Align2::LEFT_CENTER,
            format!("≈ {:.1} L · {}", cost.liters, money(cost.fuel_euros)).replace('.', ","),
            FontId::new(15.0, bold_family()),
            ECO_INK,
        );
        // Péages à venir ; inconnu reste « à confirmer », jamais 0.
        let toll_txt = match (cost.toll_euros, cost.total_euros) {
            (Some(t), Some(all)) if t > 0.0 => format!("Péages {} · Reste {}", money(t), money(all)),
            (Some(_), Some(all)) => format!("Sans péage · Reste {}", money(all)),
            _ => "Péages à confirmer".to_string(),
        };
        painter.text(
            Pos2::new(card.min.x + 150.0, card.min.y + 58.0),
            Align2::LEFT_CENTER,
            toll_txt,
            FontId::new(13.5, bold_family()),
            TEXT2(),
        );
        // Boutons de la carte.
        let mut open_controls = false;
        let btn_y = card.bottom() - 46.0;
        let mut x = card.left() + 14.0;
        for (label, icon) in [("Le trajet", 0), ("Options", 1)] {
            let gl = painter.layout_no_wrap(label.to_string(), FontId::new(14.5, bold_family()), TEXT());
            let r = Rect::from_min_size(Pos2::new(x, btn_y), Vec2::new(gl.size().x + 56.0, 38.0));
            let id = ui.id().with(("navbtn", label));
            let resp = ui.interact(r, id, Sense::click());
            painter.rect_filled(r, 19.0, if resp.hovered() { ACCENT_SOFT() } else { SURFACE2() });
            if icon == 0 {
                icons::list(painter, r.left_center() + Vec2::new(20.0, 0.0), 7.0, TEXT());
            } else {
                icons::sliders(painter, r.left_center() + Vec2::new(20.0, 0.0), 7.0, TEXT());
            }
            painter.galley(Pos2::new(r.left() + 38.0, r.center().y - gl.size().y / 2.0), gl, TEXT());
            if resp.clicked() && icon == 1 && !self.gps {
                open_controls = true;
            }
            if resp.clicked() && icon == 0 {
                self.panel = if self.panel == 0 { 1 } else { 0 };
            }
            x = r.right() + 8.0;
        }
        if open_controls {
            self.controls_open = !self.controls_open;
        }
        // Mode (pastille verte) et fermeture.
        let gl = painter.layout_no_wrap(self.title.clone(), FontId::new(14.5, bold_family()), Color32::WHITE);
        let chip = Rect::from_min_size(Pos2::new(card.right() - gl.size().x - 52.0 - 14.0, btn_y), Vec2::new(gl.size().x + 52.0, 38.0));
        painter.rect_filled(chip, 19.0, self.color);
        icons::leaf(painter, chip.left_center() + Vec2::new(20.0, 0.0), 7.0, Color32::WHITE);
        painter.galley(Pos2::new(chip.left() + 36.0, chip.center().y - gl.size().y / 2.0), gl, Color32::WHITE);
        let close = Rect::from_center_size(Pos2::new(card.right() - 38.0, card.top() + 38.0), Vec2::splat(46.0));
        let cr = ui.interact(close, ui.id().with("nav-close"), Sense::click());
        painter.circle_filled(close.center(), 23.0, if cr.hovered() { FAST_SOFT() } else { SURFACE2() });
        icons::close(painter, close.center(), 7.0, DANGER);
        if cr.clicked() {
            quit = true;
        }
        quit
    }

    /// Anneau de vitesse, conseil Éco, limitation et route courante.
    fn draw_speed_gauge(&self, painter: &Painter, l: &Layout, g: &Guidance) {
        let card = l.card;
        let kmh = self.cruise_kmh();
        // Vitesse et limitation, route courante.
        let sp = Pos2::new(card.left() + 56.0, card.top() - 52.0);
        painter.circle_filled(sp + Vec2::new(0.0, 3.0), 42.0, Color32::from_black_alpha(36));

        let speed = if self.paused || g.arrived { 0.0 } else { kmh };
        let sa = speed_advice(&self.route, g.progress, speed);
        let ring = match sa.state {
            SpeedState::Orange => Color32::from_rgb(0xF5, 0x9E, 0x0B),
            SpeedState::Red => Color32::from_rgb(0xE5, 0x4B, 0x4B),
            _ => ECO,
        };
        painter.circle(sp, 42.0, SURFACE(), Stroke::new(4.0, ring));
        if let Some(a) = sa.advice {
            let (label, v) = if sa.over_limit { ("Limite", sa.limit.unwrap_or(a)) } else { ("Éco", a) };
            let r = Rect::from_center_size(sp + Vec2::new(0.0, 50.0), Vec2::new(78.0, 24.0));
            painter.rect_filled(r, 12.0, if sa.over_limit { DANGER } else { ECO });
            painter.text(r.center(), Align2::CENTER_CENTER, format!("{label} {v:.0}"), FontId::new(13.0, bold_family()), Color32::WHITE);
        }

        painter.text(sp - Vec2::new(0.0, 5.0), Align2::CENTER_CENTER, format!("{speed:.0}"), FontId::new(32.0, xbold_family()), TEXT());
        painter.text(sp + Vec2::new(0.0, 22.0), Align2::CENTER_CENTER, "km/h", FontId::new(12.5, bold_family()), TEXT2());
        if let Some(l) = g.limit {
            let lc = sp + Vec2::new(40.0, -34.0);
            painter.circle(lc, 21.0, SURFACE(), Stroke::new(4.5, Color32::from_rgb(0xE5, 0x4B, 0x4B)));
            painter.text(lc, Align2::CENTER_CENTER, l.to_string(), FontId::new(18.0, xbold_family()), TEXT());
        }
        let road = if g.road_ref.is_empty() { road_label(&g.road_class) } else { g.road_ref.clone() };
        if !road.is_empty() {
            let gl = painter.layout_no_wrap(road, FontId::new(16.0, bold_family()), Color32::WHITE);
            let r = Rect::from_min_size(Pos2::new(sp.x + 54.0, sp.y - 20.0), Vec2::new(gl.size().x + 40.0, 40.0));
            painter.rect_filled(r, 14.0, BANNER);
            painter.galley(r.center() - gl.size() / 2.0, gl, Color32::WHITE);
        }
    }

    /// Commandes de la simulation (pause, vitesse, sortie de route).
    fn draw_sim_controls(&mut self, ctx: &egui::Context, l: &Layout) {
        let card = l.card;
        // Commandes de simulation.
        if self.controls_open && !self.gps {
            egui::Area::new(egui::Id::new("nav-controls"))
                .fixed_pos(Pos2::new(card.left() + 14.0, card.top() - 12.0))
                .pivot(Align2::LEFT_BOTTOM)
                .show(ctx, |ui| {
                    theme::card().show(ui, |ui| {
                        ui.label(bold("Simulation", 15.0));
                        ui.horizontal(|ui| {
                            if theme::chip(ui, if self.paused { "▶ Reprendre" } else { "Pause" }, self.paused).clicked() {
                                self.paused = !self.paused;
                            }
                            for m in [1.0, 4.0, 10.0, 30.0] {
                                if theme::chip(ui, &format!("×{m}"), self.speed_mult == m).clicked() {
                                    self.speed_mult = m;
                                }
                            }
                        });
                        if theme::secondary_button(ui, "Sortir de la route").clicked() {
                            self.deviate = 140.0;
                            self.controls_open = false;
                        }
                    });
                });
        }
    }

    /// Bouton de recentrage : caméra libre ou zoom manuel.
    fn draw_recenter(&mut self, ui: &mut egui::Ui, painter: &Painter, l: &Layout) {
        let (rect, card) = (l.rect, l.card);
        // Recentrage : caméra libre ou zoom manuel.
        if self.free || !self.auto_zoom {
            let c = Pos2::new(rect.right() - 44.0, card.top() - 40.0);
            let r = Rect::from_center_size(c, Vec2::splat(54.0));
            let resp = ui.interact(r, ui.id().with("recenter"), Sense::click());
            painter.circle_filled(c + Vec2::new(0.0, 3.0), 27.0, Color32::from_black_alpha(36));
            painter.circle_filled(c, 27.0, if resp.hovered() { ACCENT_SOFT() } else { SURFACE() });
            icons::locate(painter, c, 10.0, BLUE);
            if resp.clicked() {
                self.free = false;
                self.auto_zoom = true;
            }
        }
    }

    /// Écran d'arrivée : gain, bilan du mois.
    fn draw_arrival(&self, painter: &Painter, l: &Layout) {
        let rect = l.rect;
        if self.g.arrived {
            let r = Rect::from_center_size(rect.center(), Vec2::new(380.0, 150.0));
            painter.rect_filled(r, 24.0, ECO);
            let dest = self.to.get("label").and_then(Value::as_str).unwrap_or("");
            let sub = [dest.split(',').next().unwrap_or("").trim().to_string(), format!("{:.0} km", self.route.km), self.title.clone()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
            painter.text(
                r.center() + Vec2::new(0.0, -50.0),
                Align2::CENTER_CENTER,
                sub,
                FontId::new(13.0, bold_family()),
                Color32::WHITE.gamma_multiply(0.85),
            );
            let month = if self.gps { self.month_line.clone() } else { "Les démos ne comptent pas dans le bilan.".to_string() };
            painter.text(
                r.center() + Vec2::new(0.0, 52.0),
                Align2::CENTER_CENTER,
                month,
                FontId::new(13.0, bold_family()),
                Color32::WHITE.gamma_multiply(0.9),
            );
            painter.text(
                r.center() - Vec2::new(0.0, 18.0),
                Align2::CENTER_CENTER,
                "Vous êtes arrivé",
                FontId::new(26.0, xbold_family()),
                Color32::WHITE,
            );
            let gain = match self.saving {
                Some(g) if g > 0.005 => format!("Gain estimé : +{}", crate::app::euros(g)),
                Some(_) => "Trajet de référence".to_string(),
                None => "Gain à confirmer".to_string(),
            };
            painter.text(r.center() + Vec2::new(0.0, 20.0), Align2::CENTER_CENTER, gain, FontId::new(17.0, xbold_family()), Color32::WHITE);
        }
    }
}

/// Rectangles de l'écran de guidage, calculés une fois par image.
struct Layout {
    rect: Rect,
    col_w: f32,
    top: Rect,
    card: Rect,
}

impl NavSession {
    fn status_label(&self) -> &'static str {
        if !self.gps {
            "DÉMO · POSITION SIMULÉE"
        } else if self.gps_lost {
            "GPS PERDU · EN ATTENTE DU SIGNAL"
        } else if self.last_fix.is_none() {
            match platform::location().map(|l| l.state()) {
                Some(GpsState::Unavailable) => "GPS INDISPONIBLE",
                _ => "RECHERCHE DU GPS…",
            }
        } else if self.matched.is_none() {
            "HORS DU TRAJET"
        } else {
            "GPS"
        }
    }

    /// Liste des étapes / routes du trajet ; renvoie le point à montrer si une ligne est cliquée.
    fn trip_panel(&mut self, ctx: &egui::Context, rect: Rect, col_w: f32, card_top: f32) -> Option<LatLon> {
        let mut pick = None;
        let progress = self.g.progress;
        let h = (card_top - rect.top() - 150.0).clamp(160.0, 520.0);
        egui::Area::new(egui::Id::new("nav-trip"))
            .fixed_pos(Pos2::new(rect.left() + 12.0, card_top - 12.0 - 70.0))
            .pivot(Align2::LEFT_BOTTOM)
            .show(ctx, |ui| {
                theme::card().show(ui, |ui| {
                    ui.set_width(col_w - 40.0);
                    ui.horizontal(|ui| {
                        if theme::chip(ui, "Étapes", self.panel == 1).clicked() {
                            self.panel = 1;
                        }
                        if theme::chip(ui, "Routes", self.panel == 2).clicked() {
                            self.panel = 2;
                        }
                    });
                    egui::ScrollArea::vertical().max_height(h).show(ui, |ui| {
                        if self.panel == 1 {
                            for r in step_rows(&self.route).into_iter().filter(|r| r.at + 12.0 >= progress) {
                                let done = false;
                                let col = if done { TEXT2() } else { TEXT() };
                                let (rr, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::click());
                                let p = ui.painter_at(rr);
                                if resp.hovered() {
                                    p.rect_filled(rr, 12.0, ACCENT_SOFT());
                                }
                                draw_maneuver(&p, rr.left_center() + Vec2::new(24.0, 2.0), r.kind, col, 0.5);
                                let mut t = r.instruction.clone();
                                if t.ends_with('.') {
                                    t.pop();
                                }
                                p.text(
                                    rr.left_center() + Vec2::new(54.0, -8.0),
                                    Align2::LEFT_CENTER,
                                    t,
                                    FontId::new(14.5, bold_family()),
                                    col,
                                );
                                let d =
                                    if done { "fait".to_string() } else { format!("dans {}", fmt_distance((r.at - progress).max(0.0))) };
                                p.text(
                                    rr.left_center() + Vec2::new(54.0, 12.0),
                                    Align2::LEFT_CENTER,
                                    d,
                                    FontId::proportional(12.5),
                                    TEXT2(),
                                );
                                if resp.clicked() {
                                    pick = Some(r.point);
                                }
                            }
                        } else {
                            for r in road_rows(&self.route).into_iter().filter(|r| r.to >= progress) {
                                let done = false;
                                let col = if done { TEXT2() } else { TEXT() };
                                let (rr, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::click());
                                let p = ui.painter_at(rr);
                                if resp.hovered() {
                                    p.rect_filled(rr, 12.0, ACCENT_SOFT());
                                }
                                let name = if r.name.is_empty() { road_label(&r.class) } else { r.name.clone() };
                                let name = if name.is_empty() { "Route sans numéro".to_string() } else { name };
                                p.text(
                                    rr.left_center() + Vec2::new(14.0, -8.0),
                                    Align2::LEFT_CENTER,
                                    name,
                                    FontId::new(14.5, bold_family()),
                                    col,
                                );
                                let len = format!("{:.1} km", (r.to - r.from) / 1000.0).replace('.', ",");
                                let sub = if r.toll { format!("{len} · péage") } else { len };
                                p.text(
                                    rr.left_center() + Vec2::new(14.0, 12.0),
                                    Align2::LEFT_CENTER,
                                    sub,
                                    FontId::proportional(12.5),
                                    TEXT2(),
                                );
                                let at =
                                    if done { "fait".to_string() } else { format!("dans {}", fmt_distance((r.from - progress).max(0.0))) };
                                p.text(
                                    rr.right_center() - Vec2::new(12.0, 0.0),
                                    Align2::RIGHT_CENTER,
                                    at,
                                    FontId::proportional(12.5),
                                    TEXT2(),
                                );
                                if resp.clicked() {
                                    pick = self.route.geom.point_at(r.from).into();
                                }
                            }
                        }
                    });
                });
            });
        pick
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
        p.text(c, Align2::CENTER_CENTER, "⚑", FontId::proportional(22.0 * k), BANNER);
        return;
    }
    if matches!(kind, 26 | 27) {
        p.circle_stroke(c + Vec2::new(0.0, 6.0 * k), 12.0 * k, Stroke::new(4.0 * k, color));
    }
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
        }
        platform::stop_audio();
        // Fin du guidage (arrivée ou sortie) : la trace GPS est enregistrée en GPX.
        if let Some(r) = &mut self.recorder {
            r.finish();
        }
    }
}
