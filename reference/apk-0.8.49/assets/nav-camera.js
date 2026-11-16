(function (t) {
  "use strict";
  const e = (t, e, s) => Math.max(e, Math.min(s, t)),
    s = (t, e, s) => t + (e - t) * s;
  class i {
    constructor() {
      this.last = null;
      this.speed = null;
      this.zoom = null;
      this.pitch = null;
      this.outSince = null;
      this.route = null;
      this.contextAt = -1 / 0;
    }
    context(t, s, i, n) {
      if (this.route !== t) {
        this.route = t;
        this.turns = (t.steps || [])
          .filter((t) => ![1, 2, 3, 5, 6, 8].includes(t.type))
          .map((e) => ({ distance: t.cumulative[e.begin], type: e.type }))
          .filter((t) => Number.isFinite(t.distance))
          .sort((t, e) => t.distance - e.distance);
        this.contextAt = -1 / 0;
      }
      if (n - this.contextAt < 250) return this.cached;
      this.contextAt = n;
      let o = 0,
        h = this.turns.length;
      while (o < h) {
        const t = (o + h) >> 1;
        if (this.turns[t].distance < s - 12) o = t + 1;
        else h = t;
      }
      const l = this.turns[o],
        a = this.turns[o + 1];
      let c = null,
        u = t.roads?.segments || [];
      o = 0;
      h = u.length - 1;
      while (o < h) {
        const t = (o + h) >> 1;
        if (u[t].to < s) o = t + 1;
        else h = t;
      }
      c = u[o];
      const d = e((i / 3.6) * 12, 100, 350),
        r = [0, 0.33, 0.66, 1].map((e) => HC.pointAt(t, s + e * d));
      let m = 0,
        p = null;
      for (let t = 1; t < r.length; t++) {
        if (HC.distance(r[t - 1], r[t]) < 3) continue;
        const e = HC.bearing(r[t - 1], r[t]);
        if (p != null) m += Math.abs(HC.angleDelta(p, e));
        p = e;
      }
      return (this.cached = {
        distance: l ? Math.max(0, l.distance - s) : 1 / 0,
        second: a ? Math.max(0, a.distance - s) : 1 / 0,
        road: c,
        bend: m,
      });
    }
    update(t) {
      const i = this.last == null ? 0 : e(t.now - this.last, 0, 250);
      this.last = t.now;
      const n = Number.isFinite(t.speed) ? e(t.speed, 0, 180) : null;
      if (this.speed == null) this.speed = n ?? 30;
      else if (n != null) this.speed = s(this.speed, n, 1 - Math.exp(-i / 3e3));
      const o = this.speed / 3.6,
        h = this.context(t.route, t.progress, this.speed, t.now),
        l = ["motorway", "trunk"].includes(h.road?.roadClass),
        a =
          h.road?.urban ||
          ["residential", "living_street"].includes(h.road?.roadClass);
      let c = e(180 + o * 24, 200, 1250) * (l ? 1.25 : a ? 0.8 : 1);
      if (h.bend > 35) c *= 0.72;
      const u = e(120 + o * 32, 220, 1350),
        d = !t.offRoute && h.distance < u;
      let r = a ? 49 : 55,
        m = "cruise";
      if (d) {
        const t = e(h.distance / u, 0, 1),
          i = e(h.distance * 0.8 + 100, 115, c);
        c = s(i, c, t * t);
        r = s(42, r, t);
        m = "approach";
        if (h.second - h.distance < e(o * 8, 70, 200)) {
          c = Math.max(c, Math.min(800, h.second * 0.85 + 100));
          m = "combined";
        }
      }
      const p = Math.max(250, t.width || 390),
        f = Math.max(200, t.height || 450),
        M = e(((c * p) / f) * 0.9, 100, 2200),
        w = e(t.latitude ?? 43, -85, 85);
      let x = e(
        Math.log2(
          (40075016.68557849 * Math.cos((w * Math.PI) / 180) * p) / (512 * M),
        ),
        12,
        18,
      );
      const b = Number.isFinite(t.manualZoom);
      if (b) {
        this.zoom = t.manualZoom;
        this.outSince = null;
      } else if (this.zoom == null) this.zoom = x;
      else {
        const e = x - this.zoom;
        if (Math.abs(e) < 0.06) this.outSince = null;
        else if (e < 0) {
          if (this.outSince == null) this.outSince = t.now;
          if (t.now - this.outSince >= 2500)
            this.zoom -= Math.min(-e, i * 2e-4);
        } else {
          this.outSince = null;
          this.zoom += Math.min(e, i * 45e-5);
        }
      }
      if (this.pitch == null) this.pitch = r;
      else this.pitch += e(r - this.pitch, -i * 0.004, i * 0.004);
      return {
        zoom: this.zoom,
        pitch: b ? null : this.pitch,
        mode: m,
        filteredSpeed: this.speed,
        distance: h.distance,
        ahead: c,
      };
    }
  }
  t.HCNavCamera = i;
})(typeof window === "undefined" ? globalThis : window);
