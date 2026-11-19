/*
 * Radiographie d'un itinéraire à partir des tags bruts renvoyés par le moteur (messages BRouter).
 * Rien ici ne décide d'un tracé : on mesure ce que le conducteur subirait.
 * Définitions et seuils : docs/MOTEUR-MODES.md §4.5 et §4.8.
 */
'use strict';

const R_EARTH = 6371008.8;
const rad = (x) => (x * Math.PI) / 180;

/** Distance en mètres entre deux points [lat, lon]. */
function dist(a, b) {
  const dLat = rad(b[0] - a[0]),
    dLon = rad(b[1] - a[1]);
  const h = Math.sin(dLat / 2) ** 2 + Math.cos(rad(a[0])) * Math.cos(rad(b[0])) * Math.sin(dLon / 2) ** 2;
  return 2 * R_EARTH * Math.asin(Math.sqrt(h));
}

function bearing(a, b) {
  const y = Math.sin(rad(b[1] - a[1])) * Math.cos(rad(b[0]));
  const x =
    Math.cos(rad(a[0])) * Math.sin(rad(b[0])) -
    Math.sin(rad(a[0])) * Math.cos(rad(b[0])) * Math.cos(rad(b[1] - a[1]));
  return (Math.atan2(y, x) * 180) / Math.PI;
}

const turn = (b1, b2) => Math.abs(((b2 - b1 + 540) % 360) - 180);

function parseTags(text) {
  const out = {};
  for (const kv of String(text || '').split(' ')) {
    const i = kv.indexOf('=');
    if (i > 0) out[kv.slice(0, i)] = kv.slice(i + 1);
  }
  return out;
}

/** Lignes du moteur avec leur position le long du tracé (en mètres). */
function rows(messages) {
  const header = messages?.[0] || [];
  let at = 0,
    clock = 0;
  return (messages || []).slice(1).map((values) => {
    const raw = Object.fromEntries(header.map((h, i) => [h, values[i]]));
    const d = Number(raw.Distance) || 0,
      t = Number(raw.Time);
    const row = {
      from: at,
      to: at + d,
      d,
      dt: Number.isFinite(t) ? Math.max(0, t - clock) : 0,
      point: [Number(raw.Latitude) / 1e6, Number(raw.Longitude) / 1e6],
      way: parseTags(raw.WayTags),
      node: parseTags(raw.NodeTags),
    };
    at += d;
    if (Number.isFinite(t)) clock = t;
    return row;
  });
}

/* ---------- classement d'une ligne ---------- */

const ALLOWED = /^(yes|permissive|designated|destination|official|public)$/;

function access(w) {
  for (const key of ['motorcar', 'motor_vehicle', 'vehicle', 'access'])
    if (w[key] !== undefined) return ALLOWED.test(w[key]) ? (w[key] === 'destination' ? 'destination' : 'ok') : 'interdit';
  if (/^(track|path|footway|cycleway|steps|bridleway|pedestrian)$/.test(w.highway || '')) return 'interdit';
  return 'ok';
}

/** Sens interdit : 'explicite' (tag oneway), 'implicite' (autoroute, giratoire) ou null. */
function wrongWay(w) {
  const reversed = w.reversedirection === 'yes',
    ow = w.oneway;
  if ((ow === 'yes' || ow === 'true' || ow === '1') && reversed) return 'explicite';
  if (ow === '-1' && !reversed) return 'explicite';
  if (ow === undefined && reversed && /^(roundabout|circular)$/.test(w.junction || '')) return 'explicite';
  if (ow === undefined && reversed && w.highway === 'motorway') return 'implicite';
  return null;
}

function limit(w) {
  const reversed = w.reversedirection === 'yes';
  const v = Number(reversed ? w['maxspeed:backward'] : w['maxspeed:forward']) || Number(w.maxspeed);
  return Number.isFinite(v) && v > 0 ? v : null;
}

/** Petite route au sens du conducteur (cahier §4.2 filtre 3, MOTEUR-MODES §4.5). */
function small(w) {
  const hw = w.highway || '';
  if (/^(service|living_street|residential|track|path|road)$/.test(hw)) return hw;
  if (hw === 'unclassified' && !(limit(w) >= 70)) return 'unclassified';
  if (/^(1|1\.5)$/.test(w.lanes || '') && !/^(yes|true|1|-1|reversible)$/.test(w.oneway || '') && !/^motorway/.test(hw))
    return 'étroite';
  return null;
}

/** 'urbain' (agglomération), 'ouvert' (hors agglomération) ou null (inconnu). */
function zone(w) {
  const hw = w.highway || '',
    v = limit(w);
  if (/^motorway/.test(hw)) return 'ouvert';
  if (w['zone:maxspeed'] || /^(residential|living_street)$/.test(hw) || w.living_street === 'yes') return 'urbain';
  if (v !== null) return v <= 50 ? 'urbain' : v >= 70 ? 'ouvert' : null;
  return null;
}

/* ---------- géométrie ---------- */

function cumulative(coords) {
  const c = [0];
  for (let i = 1; i < coords.length; i++) c.push(c[i - 1] + dist(coords[i - 1], coords[i]));
  return c;
}

function pointAt(coords, cum, s) {
  if (s <= 0) return coords[0];
  if (s >= cum.at(-1)) return coords.at(-1);
  let lo = 0,
    hi = cum.length - 1;
  while (hi - lo > 1) {
    const mid = (lo + hi) >> 1;
    cum[mid] <= s ? (lo = mid) : (hi = mid);
  }
  const f = (s - cum[lo]) / Math.max(1e-9, cum[hi] - cum[lo]);
  return [coords[lo][0] + f * (coords[hi][0] - coords[lo][0]), coords[lo][1] + f * (coords[hi][1] - coords[lo][1])];
}

/** Regroupe des positions proches (m) en événements. */
function cluster(events, gap) {
  const out = [];
  for (const e of events.sort((a, b) => a.at - b.at))
    if (!out.length || e.at - out.at(-1).at > gap) out.push(e);
  return out;
}

/* ---------- radiographie ---------- */

function analyze(route, messages) {
  const coords = route.coordinates,
    cum = cumulative(coords),
    L = cum.at(-1),
    edge = Math.min(500, 0.15 * L),
    middle = (a, b) => b > edge && a < L - edge,
    list = rows(messages),
    flags = [];
  const out = {
    km: Math.round(L / 100) / 10,
    tagsKnown: list.length > 0,
    wrongWayM: 0,
    wrongWayImplicitM: 0,
    forbiddenM: 0,
    destinationTransitM: 0,
    smallMiddleM: 0,
    smallByType: {},
    villages: 0,
    signals: 0,
    stops: 0,
    giveWays: 0,
    levelCrossings: 0,
    maneuvers: 0,
    roundabouts: 0,
    uTurns: 0,
    loops: 0,
    suspects: 0,
    motorwayRuns: 0,
    paidRuns: 0,
    classKm: {},
    classSpeed: {},
    detour: null,
  };
  if (!list.length) return { metrics: out, flags };

  // Lignes : légalité, petites routes, classes, nœuds.
  for (const r of list) {
    const w = r.way,
      hw = (w.highway || 'inconnu').replace(/_link$/, '');
    out.classKm[hw] = (out.classKm[hw] || 0) + r.d / 1000;
    const band = `${hw}@${limit(w) ?? '?'}`;
    out.classSpeed[band] ||= { m: 0, s: 0 };
    out.classSpeed[band].m += r.d;
    out.classSpeed[band].s += r.dt;
    const ww = wrongWay(w);
    if (ww === 'explicite') {
      out.wrongWayM += r.d;
      flags.push({ kind: 'contre-sens', at: r.from, point: r.point, detail: `${w.highway} oneway=${w.oneway || '(giratoire)'} sur ${Math.round(r.d)} m` });
    } else if (ww === 'implicite') out.wrongWayImplicitM += r.d;
    const a = access(w);
    if (a === 'interdit') {
      out.forbiddenM += r.d;
      flags.push({ kind: 'accès interdit', at: r.from, point: r.point, detail: `${w.highway} ${['motorcar', 'motor_vehicle', 'vehicle', 'access'].filter((k) => w[k]).map((k) => k + '=' + w[k]).join(' ')}` });
    } else if (a === 'destination' && middle(r.from, r.to)) out.destinationTransitM += r.d;
    const s = small(w);
    if (s && middle(r.from, r.to)) {
      const len = Math.min(r.to, L - edge) - Math.max(r.from, edge);
      out.smallMiddleM += len;
      out.smallByType[s] = (out.smallByType[s] || 0) + len;
    }
    const n = r.node;
    if (n.highway === 'traffic_signals' || n.crossing === 'traffic_signals') out.signals++;
    if (n.highway === 'stop') out.stops++;
    if (n.highway === 'give_way') out.giveWays++;
    if (n.railway === 'level_crossing') out.levelCrossings++;
  }

  // Petites routes : signaler les morceaux continus de plus de 150 m hors extrémités.
  let run = null;
  for (const r of list) {
    const s = small(r.way) && middle(r.from, r.to);
    if (s) run = run ? { ...run, to: r.to, point: run.point } : { from: r.from, to: r.to, point: r.point, type: small(r.way) };
    if (!s || r === list.at(-1)) {
      if (run && run.to - run.from >= 150)
        flags.push({ kind: 'petite route', at: run.from, point: run.point, detail: `${run.type}, ${Math.round(run.to - run.from)} m` });
      run = null;
    }
  }

  // Villages : passage d'un tronçon ouvert (≥ 400 m) à un tronçon urbain (≥ 150 m), hors extrémités.
  const runs = [];
  let state = null;
  for (const r of list) {
    const z = zone(r.way) || state;
    if (!z) continue;
    if (runs.length && runs.at(-1).zone === z) runs.at(-1).to = r.to;
    else runs.push({ zone: z, from: r.from, to: r.to, point: r.point });
    state = z;
  }
  for (let i = 1; i < runs.length; i++) {
    const prev = runs[i - 1],
      cur = runs[i];
    if (cur.zone === 'urbain' && prev.zone === 'ouvert' && prev.to - prev.from >= 400 && cur.to - cur.from >= 150 && middle(cur.from, cur.to)) {
      out.villages++;
      flags.push({ kind: 'village', at: cur.from, point: cur.point, detail: `${Math.round(cur.to - cur.from)} m en agglomération` });
    }
  }

  // Autoroute : nombre de passages continus (une sortie intermédiaire = un passage de plus).
  let mw = null;
  const mwRuns = [];
  for (const r of list) {
    const isMw = /^motorway/.test(r.way.highway || '');
    if (isMw) {
      if (mw && r.from - mw.to < 300) {
        mw.to = r.to;
        mw.paid ||= r.way.toll === 'yes';
      } else mwRuns.push((mw = { from: r.from, to: r.to, paid: r.way.toll === 'yes' }));
    }
  }
  out.motorwayRuns = mwRuns.filter((m) => m.to - m.from > 1000).length;
  out.paidRuns = mwRuns.filter((m) => m.paid && m.to - m.from > 1000).length;

  // Manœuvres (consignes vocales hors « continue », départ et arrivée).
  for (const s of route.steps || []) {
    if ([8, 4].includes(s.type) || s.begin === 0) continue;
    out.maneuvers++;
    if ([26, 27].includes(s.type)) out.roundabouts++;
    if ([12, 13].includes(s.type)) flags.push({ kind: 'demi-tour annoncé', at: cum[s.begin] || 0, point: coords[s.begin], detail: s.instruction });
  }

  // Demi-tours géométriques : cap inversé (> 150°) sur ±30 m, hors 300 m des extrémités.
  const uturns = [];
  for (let i = 1; i < coords.length - 1; i++) {
    const s = cum[i];
    if (s < 300 || s > L - 300) continue;
    const a = pointAt(coords, cum, s - 30),
      b = pointAt(coords, cum, s + 30);
    if (dist(a, coords[i]) < 10 || dist(coords[i], b) < 10) continue;
    // Retour sur ses pas (à ±80 et ±150 m, moins de 30 m d'écart) : un lacet de montagne n'en est pas un.
    if (
      turn(bearing(a, coords[i]), bearing(coords[i], b)) > 150 &&
      [80, 150].every((d) => dist(pointAt(coords, cum, s - d), pointAt(coords, cum, s + d)) < 30)
    )
      uturns.push({ at: s, point: coords[i] });
  }
  for (const u of cluster(uturns, 100)) {
    out.uTurns++;
    flags.push({ kind: 'demi-tour', at: u.at, point: u.point, detail: 'revient sur ses pas' });
  }

  // Boucles : le tracé repasse à moins de 20 m d'un point déjà parcouru ≥ 500 m plus tôt.
  const heading = (x) => bearing(pointAt(coords, cum, x - 15), pointAt(coords, cum, x + 15));
  const step = 20,
    samples = [];
  for (let s = 0; s <= L; s += step) samples.push({ s, p: pointAt(coords, cum, s) });
  const cell = (p) => `${Math.floor(p[0] / 0.0005)}:${Math.floor(p[1] / 0.0007)}`,
    grid = new Map(),
    loops = [];
  for (const q of samples) {
    const [ci, cj] = cell(q.p).split(':').map(Number);
    for (let di = -1; di <= 1; di++)
      for (let dj = -1; dj <= 1; dj++)
        for (const o of grid.get(`${ci + di}:${cj + dj}`) || [])
          if (q.s - o.s >= 500 && dist(q.p, o.p) < 20 && q.s > 300 && q.s < L - 300) {
            // Même sens (tour complet) ou sens inverse (aller-retour) : vraie boucle. Un croisement à
            // angle droit est un échangeur à niveaux séparés (bretelle en trèfle) : ignoré.
            const h = turn(heading(q.s), heading(o.s));
            if (h < 45 || h > 135) loops.push({ at: q.s, point: q.p, back: Math.round(q.s - o.s), reverse: h > 135 });
          }
    const k = cell(q.p);
    if (!grid.has(k)) grid.set(k, []);
    grid.get(k).push(q);
  }
  for (const l of cluster(loops, 300)) {
    out.loops++;
    flags.push({ kind: 'boucle', at: l.at, point: l.point, detail: `repasse au même endroit après ${l.back} m${l.reverse ? ', en sens inverse (aller-retour)' : ''}` });
  }

  // Détours suspects : fenêtre glissante dont la longueur dépasse 2,2 fois la distance à vol d'oiseau.
  const W = Math.max(1500, Math.min(5000, 0.05 * L)),
    suspects = [];
  for (let s = edge; s + W <= L - edge; s += 250) {
    const straight = dist(pointAt(coords, cum, s), pointAt(coords, cum, s + W));
    if (straight > 150 && W / straight > 2.2) suspects.push({ at: s + W / 2, point: pointAt(coords, cum, s + W / 2), ratio: W / straight });
  }
  for (const x of cluster(suspects, W)) {
    out.suspects++;
    flags.push({ kind: 'détour suspect', at: x.at, point: x.point, detail: `${(x.ratio).toFixed(1)} fois la distance directe sur ${Math.round(W)} m` });
  }

  out.detour = Math.round((L / Math.max(1, dist(coords[0], coords.at(-1)))) * 100) / 100;
  out.wrongWayM = Math.round(out.wrongWayM);
  out.wrongWayImplicitM = Math.round(out.wrongWayImplicitM);
  out.forbiddenM = Math.round(out.forbiddenM);
  out.destinationTransitM = Math.round(out.destinationTransitM);
  out.smallMiddleM = Math.round(out.smallMiddleM);
  for (const k of Object.keys(out.smallByType)) out.smallByType[k] = Math.round(out.smallByType[k]);
  for (const k of Object.keys(out.classKm)) out.classKm[k] = Math.round(out.classKm[k] * 10) / 10;
  // Vitesse moyenne simulée par classe et limite (km, km/h) : diagnostic des durées.
  for (const [k, v] of Object.entries(out.classSpeed))
    out.classSpeed[k] = { km: Math.round(v.m / 100) / 10, kmh: v.s > 0 ? Math.round((v.m / v.s) * 36) / 10 : null };
  out.maneuversPer10km = Math.round((out.maneuvers / Math.max(0.1, L / 10000)) * 10) / 10;
  return { metrics: out, flags: flags.sort((a, b) => a.at - b.at) };
}

module.exports = { analyze, rows, parseTags, wrongWay, small, zone, limit, dist };
