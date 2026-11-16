(function (t) {
  "use strict";
  const s = (t, s, e) => Math.max(s, Math.min(e, t));
  class e {
    constructor(t) {
      this.route = t;
      this.state = null;
      this.target = null;
      this.started = 0;
      this.duration = 900;
      this.lastFixTime = 0;
      this.lastMatch = null;
      this.rawFix = null;
      this.reacquiredAt = 0;
    }
    at(t) {
      const e = this.route,
        a = e.cumulative;
      t = s(t, 0, a.at(-1));
      let i = 0,
        r = a.length - 2;
      while (i < r) {
        let s = (i + r + 1) >> 1;
        if (a[s] <= t) i = s;
        else r = s - 1;
      }
      const n = i,
        o = s((t - a[n]) / (a[n + 1] - a[n] || 1), 0, 1),
        l = e.coordinates[n],
        h = e.coordinates[n + 1];
      return [l[0] + (h[0] - l[0]) * o, l[1] + (h[1] - l[1]) * o];
    }
    pose(t) {
      const s = this.at(t),
        e = this.route.cumulative.at(-1);
      let a = s,
        i = this.at(Math.min(e, t + 5));
      if (HC.distance(a, i) < 0.2) a = this.at(Math.max(0, t - 5));
      return {
        lat: s[0],
        lon: s[1],
        heading: HC.bearing(a, i),
        progress: t,
        snapped: true,
      };
    }
    match(t) {
      if (
        !Number.isFinite(t.lat) ||
        !Number.isFinite(t.lon) ||
        !Number.isFinite(t.accuracy) ||
        t.accuracy > 50
      )
        return null;
      const e = this.route,
        a = e.cumulative,
        i = t.time || Date.now(),
        r = this.lastFixTime ? s((i - this.lastFixTime) / 1e3, 0, 15) : 0;
      if (this.lastFixTime && i - this.lastFixTime > 2e4) this.lastMatch = null;
      let n = null,
        o = 1 / 0,
        l = 0,
        h = a.length - 1;
      if (this.lastMatch) {
        const t = Math.max(110, r * 55 + 10),
          s = this.lastMatch.progress - t,
          e = this.lastMatch.progress + t;
        let i = 0,
          n = a.length - 1;
        while (i < n) {
          const t = (i + n) >> 1;
          if (a[t] < s) i = t + 1;
          else n = t;
        }
        l = Math.max(0, i - 1);
        i = l;
        n = a.length - 1;
        while (i < n) {
          const t = (i + n + 1) >> 1;
          if (a[t] > e) n = t - 1;
          else i = t;
        }
        h = Math.min(a.length - 1, i + 1);
      }
      for (let s = l; s < h; s++) {
        const i = HC.project(
            [t.lat, t.lon],
            e.coordinates[s],
            e.coordinates[s + 1],
          ),
          l = a[s] + HC.distance(e.coordinates[s], i.pos);
        if (
          this.lastMatch &&
          Math.abs(l - this.lastMatch.progress) > Math.max(90, r * 55)
        )
          continue;
        let h = i.meters;
        if (this.lastMatch) h += Math.abs(l - this.lastMatch.progress) * 0.08;
        if (h < o) {
          o = h;
          n = { ...i, index: s, progress: l };
        }
      }
      const d = s(t.accuracy * 1.6, 25, 50);
      if (
        (!n || n.meters > d) &&
        (!this.reacquiredAt || i - this.reacquiredAt >= 2e3)
      ) {
        this.reacquiredAt = i;
        const s = HC.match(e, [t.lat, t.lon], null);
        if (s.meters <= d) n = s;
      }
      if (!n || n.meters > d) return null;
      this.lastMatch = n;
      return n;
    }
    push(t, e, a, i = null) {
      if (this.lastFixTime && t.time && t.time <= this.lastFixTime)
        return false;
      const r = this.sample(a);
      this.duration = this.lastFixTime
        ? s((t.time || Date.now()) - this.lastFixTime, 300, 1400)
        : 900;
      this.lastFixTime = t.time || Date.now();
      this.started = a;
      let n = e
        ? this.pose(e.progress)
        : i
          ? {
              ...i.pose,
              road: i,
              progress: 0,
              snapped: false,
              roadSnapped: true,
            }
          : {
              lat: t.lat,
              lon: t.lon,
              heading: this.rawHeading(t, r),
              progress: 0,
              snapped: false,
            };
      if (
        r &&
        n.snapped &&
        r.snapped &&
        n.progress < r.progress &&
        r.progress - n.progress < 12
      )
        n = this.pose(r.progress);
      this.rawFix = { ...t };
      this.state = r || n;
      this.target = n;
      return true;
    }
    rawHeading(t, s) {
      const e = this.rawFix;
      if (e && HC.distance([e.lat, e.lon], [t.lat, t.lon]) >= 4)
        return HC.bearing([e.lat, e.lon], [t.lat, t.lon]);
      if (Number.isFinite(t.bearing) && t.speed >= 8 && t.accuracy <= 30)
        return t.bearing;
      return s?.heading || 0;
    }
    sample(t) {
      if (!this.target) return null;
      const a = this.state,
        i = this.target,
        r = s((t - this.started) / this.duration, 0, 1);
      if (a.road && i.road && a.road.key === i.road.key) {
        const t = new e(i.road.route),
          s = t.pose(a.road.progress + (i.road.progress - a.road.progress) * r);
        if (i.road.reverse) s.heading = (s.heading + 180) % 360;
        return {
          ...i,
          ...s,
          snapped: false,
          roadSnapped: true,
          road: {
            ...i.road,
            progress: a.road.progress + (i.road.progress - a.road.progress) * r,
          },
        };
      }
      if (a.snapped && i.snapped)
        return this.pose(a.progress + (i.progress - a.progress) * r);
      return {
        ...i,
        lat: a.lat + (i.lat - a.lat) * r,
        lon: a.lon + (i.lon - a.lon) * r,
        heading:
          (a.heading + HC.angleDelta(a.heading, i.heading) * r + 360) % 360,
      };
    }
  }
  t.HCNavMotion = e;
})(typeof window === "undefined" ? globalThis : window);
