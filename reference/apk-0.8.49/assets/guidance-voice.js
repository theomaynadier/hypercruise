(function (e) {
  "use strict";
  const t = [100, 200, 300, 500, 800],
    n = {
      8: "continue",
      9: "slight_right",
      10: "right",
      11: "sharp_right",
      12: "uturn",
      13: "uturn",
      14: "slight_left",
      15: "left",
      16: "sharp_left",
      17: "ramp",
      18: "ramp_right",
      19: "ramp_left",
      20: "exit_right",
      21: "exit_left",
      22: "continue",
      23: "keep_right",
      24: "keep_left",
      25: "merge",
      26: "roundabout",
      27: "round_exit",
    };
  const i = new Set([
    "arrive",
    "recalculated",
    "demo",
    "gps_lost",
    "gps_found",
    "start",
    "preview",
  ]);
  let r = null;
  function u(e) {
    const t = Number(e?.type);
    if (t === 26) {
      const t = Number(
        e.roundabout_exit_count ??
          e.exit ??
          /\bsortie\s+(\d+)\b/i.exec(e.instruction || "")?.[1],
      );
      if (Number.isInteger(t) && t >= 1 && t <= 8) return "round_" + t;
    }
    return n[t] || null;
  }
  function o(e) {
    if (i.has(e)) return true;
    const t = /^([a-z_]+\d?)_(now|100|200|300|500|800)$/.exec(e);
    return (
      !!t && (Object.values(n).includes(t[1]) || /^round_[1-8]$/.test(t[1]))
    );
  }
  function a(e, n, i, r, o) {
    if (!Number.isFinite(n) || n < 0 || !o) return null;
    const a = u(e);
    if (!a) return null;
    const s = Number.isFinite(i) ? Math.max(0, i) : 0,
      l = s > 75,
      c = Math.max(30, Math.min(65, (s / 3.6) * 2.5));
    let f;
    if (n <= c) f = "now";
    else if (n <= 220) f = l ? "approach" : "soon";
    else if (n <= (l ? 800 : 300)) f = "soon";
    else return null;
    const d = r + ":" + f;
    if (o.has(d) || (f !== "now" && o.has(r + ":now"))) return null;
    const p =
      f === "now"
        ? "now"
        : t.reduce((e, t) => (Math.abs(t - n) < Math.abs(e - n) ? t : e), t[0]);
    o.add(d);
    if (f === "now") {
      o.add(r + ":soon");
      o.add(r + ":approach");
    }
    return { id: a + "_" + p, stage: f, key: d };
  }
  function s(e) {
    return (
      {
        "Mode démonstration. La position est simulée.": "demo",
        "Itinéraire recalculé.": "recalculated",
        "Vous êtes arrivé à destination.": "arrive",
      }[e] || null
    );
  }
  function l(e) {
    if (e?.silence) e.silence();
    if (r) {
      r.pause();
      r = null;
    }
  }
  function c(t, n) {
    if (!o(t)) return false;
    if (n) {
      if (typeof n.playGuidance === "function") {
        n.playGuidance(t);
        return true;
      }
      return false;
    }
    if (typeof e.Audio !== "function") return false;
    if (r) r.pause();
    r = new e.Audio("voice/fr/" + t + ".ogg");
    r.play().catch(() => {});
    return true;
  }
  e.HCGuidanceVoice = {
    action: u,
    cue: a,
    status: s,
    valid: o,
    play: c,
    stop: l,
    distances: t,
  };
  if (typeof module !== "undefined") module.exports = e.HCGuidanceVoice;
})(typeof window !== "undefined" ? window : globalThis);
