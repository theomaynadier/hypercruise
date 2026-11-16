(function (i) {
  "use strict";
  class s {
    constructor() {
      this.offSince = null;
      this.first = null;
      this.fixes = 0;
      this.lastTime = 0;
      this.busy = false;
      this.next = 0;
      this.confirmed = false;
    }
    observe(i, s, t) {
      if (i.time && i.time <= this.lastTime) return false;
      this.lastTime = i.time || t;
      if (s) {
        this.offSince = null;
        this.first = null;
        this.fixes = 0;
        this.confirmed = false;
        return false;
      }
      if (!Number.isFinite(i.accuracy) || i.accuracy > 30) {
        this.offSince = null;
        this.first = null;
        this.fixes = 0;
        this.confirmed = false;
        return false;
      }
      if (this.offSince == null) {
        this.offSince = t;
        this.first = [i.lat, i.lon];
      }
      this.fixes++;
      this.confirmed =
        this.fixes >= 4 &&
        t - this.offSince >= 4e3 &&
        (i.speed >= 8 || HC.distance(this.first, [i.lat, i.lon]) >= 15);
      return !this.busy && t >= this.next && this.confirmed;
    }
    begin() {
      this.busy = true;
    }
    finish(i, s) {
      this.busy = false;
      this.next = i + (s ? 5e3 : 1e4);
      this.offSince = null;
      this.first = null;
      this.fixes = 0;
      this.confirmed = false;
    }
  }
  i.HCReroute = s;
})(typeof window === "undefined" ? globalThis : window);
