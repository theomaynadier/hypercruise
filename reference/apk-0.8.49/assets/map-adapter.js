(function (t) {
  "use strict";
  const e = t.L,
    i = t.maplibregl;
  if (!i || (typeof i.supported === "function" && !i.supported())) {
    t.HCVectorUnavailable = true;
    return;
  }
  i.setWorkerUrl("vendor/maplibre-gl-csp-worker.js");
  let r = 0;
  const o = new Map();
  if (i.addProtocol)
    i.addProtocol("hcflow", async (e, i) => {
      const r =
          /^hcflow:\/\/tiles\/(\d+)\/(\d+\/\d+\/\d+\/\d+\.pbf)(\?r=\d+)?$/.exec(
            e.url,
          ),
        a = r && o.get(Number(r[1]));
      if (!a) throw new Error("Invalid traffic tile");
      await a.waitForTrafficTiles(i.signal);
      const s = await t.fetch(
        "https://appassets.androidplatform.net/tomtom-traffic/" +
          r[2] +
          (r[3] || ""),
        { signal: i.signal },
      );
      if (!s.ok) throw new Error("Traffic tile unavailable");
      return { data: await s.arrayBuffer() };
    });
  const a = (t, e = false) => {
    const i = e ? 1 : 0;
    return [
      "interpolate",
      ["exponential", 1.2],
      ["zoom"],
      5,
      t * 0.08 + i * 0.7,
      9,
      t * 0.12 + i * 0.9,
      11,
      t * 0.19 + i,
      12,
      t * 0.26 + i * 1.2,
      13,
      t * 0.38 + i * 1.5,
      14,
      t * 0.52 + i * 1.8,
      15,
      t * 0.7 + i * 2.2,
      16,
      t * 0.88 + i * 2.7,
      17,
      t + i * 3,
      20,
      t * 1.12 + i * 3,
    ];
  };
  const s = (t) => [t[1], t[0]],
    n = (t, e) => ({
      type: "Feature",
      properties: {},
      geometry: { type: t, coordinates: e },
    });
  class c {
    constructor(e) {
      this.trafficOwner = ++r;
      o.set(this.trafficOwner, this);
      this.trafficTilesAllowed = false;
      this.trafficWaiters = new Set();
      this.items = new Set();
      this.ready = false;
      this.autoPerspective = true;
      this.navigationMode = false;
      this.cameraWrite = false;
      this.m = new i.Map({
        container: e,
        style: t.HCMapStyle,
        center: [-0.3708, 43.2951],
        zoom: 12,
        maxPitch: 70,
        attributionControl: false,
        renderWorldCopies: false,
        fadeDuration: 150,
        transformCameraUpdate: (t) => this.transformCamera(t),
      });
      this.m.addControl(
        new i.AttributionControl({
          compact: true,
          customAttribution:
            '<a href="https://openfreemap.org/" target="_blank" rel="noopener">OpenFreeMap</a>',
        }),
        "bottom-right",
      );
      this.m.on("style.load", () => {
        this.ready = true;
        this.applyNavigationStyle();
        this.drawTraffic();
        this.drawTomTomTraffic();
        for (const t of this.items) t.draw();
      });
      this.m.on("styledata", () => {
        if (
          this.ready &&
          this.tomtomConfig &&
          !this.m.getSource("hc-tomtom") &&
          !this.tomtomRestore
        ) {
          this.tomtomRestore = true;
          t.setTimeout(() => {
            this.tomtomRestore = false;
            if (this.tomtomConfig && !this.m.getSource("hc-tomtom"))
              this.drawTomTomTraffic();
          }, 0);
        }
      });
      this.m.on("error", (e) => {
        if (e.sourceId === "hc-tomtom") {
          if (this.onTomTomError) this.onTomTomError();
          return;
        }
        if (t.onMapLoadError) t.onMapLoadError();
      });
      new ResizeObserver(() => this.m.resize()).observe(
        document.getElementById(e),
      );
    }
    setTrafficTileLoading(t) {
      this.trafficTilesAllowed = !!t;
      if (t) for (const t of [...this.trafficWaiters]) t();
    }
    waitForTrafficTiles(t) {
      if (t.aborted)
        return Promise.reject(new DOMException("Aborted", "AbortError"));
      if (this.trafficTilesAllowed) return Promise.resolve();
      return new Promise((e, i) => {
        const r = () => {
            this.trafficWaiters.delete(o);
            t.removeEventListener("abort", a);
          },
          o = () => {
            r();
            e();
          },
          a = () => {
            r();
            i(new DOMException("Aborted", "AbortError"));
          };
        this.trafficWaiters.add(o);
        t.addEventListener("abort", a, { once: true });
      });
    }
    setTomTomTraffic(t) {
      if (!t) this.setTrafficTileLoading(false);
      const e = t ? t.generation + ":" + t.epoch : "";
      if (e === this.tomtomKey) return;
      this.tomtomKey = e;
      this.tomtomConfig = t;
      this.drawTomTomTraffic();
    }
    drawTomTomTraffic() {
      if (!this.ready) return;
      const t = this.m,
        e = this.tomtomConfig;
      for (const e of ["hc-tomtom-outline", "hc-tomtom-line"])
        if (t.getLayer(e)) t.removeLayer(e);
      if (t.getSource("hc-tomtom")) t.removeSource("hc-tomtom");
      if (!e) return;
      t.addSource("hc-tomtom", {
        type: "vector",
        tiles: [
          (i.addProtocol
            ? "hcflow://tiles/" + this.trafficOwner + "/"
            : "https://appassets.androidplatform.net/tomtom-traffic/") +
            e.generation +
            "/{z}/{x}/{y}.pbf?r=" +
            e.epoch,
        ],
        minzoom: 0,
        maxzoom: 18,
        attribution:
          "Traffic © " +
          new Date().getFullYear() +
          ' <a href="https://www.tomtom.com/" target="_blank" rel="noopener">TomTom</a>',
      });
      const r = ["get", "relative_speed"],
        o = ["==", ["get", "road_closure"], true],
        a = [
          "any",
          o,
          [
            "all",
            ["==", ["typeof", r], "number"],
            [">=", r, 0],
            ["<", r, 0.75],
          ],
        ],
        s = ["any", o, ["<", ["to-number", r, 1], 0.35]],
        n = ["case", s, "#ed424d", "#f59e24"];
      const c = [
        "case",
        ["==", ["get", "part_of_two_way_road"], true],
        ["case", ["==", ["get", "left_hand_traffic"], true], -1, 1],
        0,
      ];
      const h = [
        "interpolate",
        ["linear"],
        ["zoom"],
        8,
        ["*", c, 0.8],
        12,
        ["*", c, 1.2],
        15,
        ["*", c, 2],
        18,
        ["*", c, 3],
      ];
      for (const e of [true, false])
        t.addLayer(
          {
            id: e ? "hc-tomtom-outline" : "hc-tomtom-line",
            source: "hc-tomtom",
            "source-layer": "Traffic flow",
            type: "line",
            filter: a,
            layout: { "line-cap": "round", "line-join": "round" },
            paint: {
              "line-color": e ? ["case", s, "#a5202d", "#b16d0c"] : n,
              "line-width": e
                ? [
                    "interpolate",
                    ["linear"],
                    ["zoom"],
                    8,
                    2.5,
                    12,
                    4,
                    15,
                    6,
                    18,
                    9,
                  ]
                : [
                    "interpolate",
                    ["linear"],
                    ["zoom"],
                    8,
                    1.5,
                    12,
                    2.5,
                    15,
                    4.5,
                    18,
                    7.5,
                  ],
              "line-offset": h,
              "line-opacity": 0.95,
            },
          },
          this.labelLayer(),
        );
      this.raiseTraffic();
    }
    getTrafficObservations() {
      if (!this.ready || !this.m.getSource("hc-tomtom")) return [];
      const t = this.tomtomTrafficState?.lastSuccess;
      if (!Number.isFinite(t) || Date.now() - t > 18e4) return [];
      return this.m
        .querySourceFeatures("hc-tomtom", { sourceLayer: "Traffic flow" })
        .slice(0, 1e3)
        .filter(
          (t) =>
            t.geometry?.type === "LineString" &&
            Number.isFinite(t.properties?.relative_speed),
        )
        .map((e) => ({
          type: "Feature",
          geometry: e.geometry,
          properties: {
            speedRatio: e.properties.relative_speed,
            confidence: 0.65,
            observedAt: t,
            roadClosure: e.properties.road_closure === true,
            source: "TomTom Orbis",
          },
        }));
    }
    getTrafficView() {
      const t = this.getTrafficBounds(),
        e = this.m.getContainer();
      let i = this.visibleWidthMeters(this.m.getZoom());
      if (this.m.unproject && e.clientWidth && e.clientHeight) {
        const t = this.m.unproject([0, e.clientHeight / 2]),
          r = this.m.unproject([e.clientWidth, e.clientHeight / 2]),
          o = Math.PI / 180,
          a = (r.lat - t.lat) * o,
          s = (r.lng - t.lng) * o,
          n =
            Math.sin(a / 2) ** 2 +
            Math.cos(t.lat * o) * Math.cos(r.lat * o) * Math.sin(s / 2) ** 2;
        i = 12742e3 * Math.asin(Math.min(1, Math.sqrt(n)));
      }
      return { ...t, widthMeters: i };
    }
    getTrafficBounds() {
      const t = this.m.getBounds();
      return {
        west: t.getWest(),
        south: Math.max(-85, t.getSouth()),
        east: t.getEast(),
        north: Math.min(85, t.getNorth()),
      };
    }
    setTrafficData(t) {
      this.trafficData = t;
      this.drawTraffic();
    }
    drawTraffic() {
      if (!this.ready) return;
      const t = this.m,
        e = this.trafficData || { type: "FeatureCollection", features: [] };
      if (t.getSource("hc-traffic")) {
        t.getSource("hc-traffic").setData(e);
        return;
      }
      t.addSource("hc-traffic", {
        type: "geojson",
        data: e,
        attribution:
          'Trafic : Bison Futé / DIR · © <a href="https://www.openstreetmap.org/copyright" target="_blank" rel="noopener">OpenStreetMap</a>',
      });
      const i = this.labelLayer(),
        r = ["match", ["get", "status"], "jam", "#ed424d", "#f59e24"],
        o = ["==", ["geometry-type"], "Point"],
        a = ["==", ["geometry-type"], "LineString"];
      const s = [
        "interpolate",
        ["exponential", 1.2],
        ["zoom"],
        8,
        1.5,
        11,
        2.4,
        13,
        3.5,
        15,
        5.5,
        17,
        8,
        20,
        10,
      ];
      t.addLayer(
        {
          id: "hc-traffic-outline",
          type: "line",
          source: "hc-traffic",
          filter: a,
          layout: { "line-cap": "round", "line-join": "round" },
          paint: {
            "line-color": [
              "match",
              ["get", "status"],
              "jam",
              "#a5202d",
              "#b16d0c",
            ],
            "line-width": [
              "interpolate",
              ["exponential", 1.2],
              ["zoom"],
              8,
              3,
              11,
              3.9,
              13,
              5,
              15,
              7,
              17,
              9.5,
              20,
              11.5,
            ],
            "line-opacity": 0.95,
          },
        },
        i,
      );
      t.addLayer(
        {
          id: "hc-traffic-line",
          type: "line",
          source: "hc-traffic",
          filter: a,
          layout: { "line-cap": "round", "line-join": "round" },
          paint: { "line-color": r, "line-width": s, "line-opacity": 1 },
        },
        i,
      );
      t.addLayer(
        {
          id: "hc-traffic-halo",
          type: "circle",
          source: "hc-traffic",
          filter: o,
          paint: {
            "circle-radius": 14,
            "circle-color": r,
            "circle-opacity": 0.15,
          },
        },
        i,
      );
      t.addLayer(
        {
          id: "hc-traffic",
          type: "circle",
          source: "hc-traffic",
          filter: o,
          paint: {
            "circle-radius": 6,
            "circle-color": r,
            "circle-stroke-color": "#fff",
            "circle-stroke-width": 2,
          },
        },
        i,
      );
      for (const e of ["hc-traffic", "hc-traffic-line"])
        t.on("click", e, (t) => {
          if (this.onTrafficFeature && t.features?.length)
            this.onTrafficFeature(t.features[0]);
        });
    }
    raiseTraffic() {
      if (!this.ready) return;
      for (const t of [
        "hc-traffic-outline",
        "hc-traffic-line",
        "hc-traffic-halo",
        "hc-traffic",
        "hc-tomtom-outline",
        "hc-tomtom-line",
      ])
        if (this.m.getLayer(t)) this.m.moveLayer(t, this.labelLayer());
    }
    visibleWidthMeters(t, e) {
      const i = Number.isFinite(e) ? e : (this.m?.getCenter?.().lat ?? 43.3),
        r = Math.max(1, this.m?.getContainer?.().clientWidth || 390);
      return (
        (40075016.68557849 *
          Math.cos((Math.min(85, Math.abs(i)) * Math.PI) / 180) *
          r) /
        (512 * Math.pow(2, t))
      );
    }
    pitchForZoom(t, e) {
      const i = this.visibleWidthMeters(t, e),
        r = this.navigationMode ? 55 : 60,
        o = [
          [7e3, 0],
          [5e3, 0.32],
          [2e3, 0.75],
          [700, 1],
        ];
      if (i >= 7e3) return 0;
      if (i <= 700) return r;
      for (let t = 1; t < o.length; t++) {
        const e = o[t - 1],
          a = o[t];
        if (i >= a[0]) {
          let t = Math.log(e[0] / i) / Math.log(e[0] / a[0]);
          t = t * t * (3 - 2 * t);
          return r * (e[1] + (a[1] - e[1]) * t);
        }
      }
      return r;
    }
    transformCamera(t) {
      if (this.cameraWrite || !this.m) return {};
      if (Math.abs(t.zoom - this.m.getZoom()) < 1e-9) return {};
      return {
        pitch: this.autoPerspective
          ? this.pitchForZoom(t.zoom, t.center?.lat)
          : 0,
      };
    }
    writeCamera(t) {
      this.cameraWrite = true;
      try {
        t();
      } finally {
        this.cameraWrite = false;
      }
      return this;
    }
    setNavigationMode(t) {
      this.navigationMode = t;
      if (t) this.autoPerspective = true;
      this.applyNavigationStyle();
      return this;
    }
    applyNavigationStyle() {
      if (!this.ready) return;
      for (const t of this.m.getStyle().layers)
        if (t.type === "symbol" && t.id.includes("shield"))
          this.m.setLayoutProperty(
            t.id,
            "visibility",
            this.navigationMode ? "none" : "visible",
          );
    }
    currentRoadAt(e, i) {
      if (!this.ready || !t.HC || !this.m.querySourceFeatures) return null;
      const r = Date.now();
      if (!this.roadCache || r - this.roadCacheAt > 1800)
        try {
          this.roadCache = this.m
            .querySourceFeatures("openmaptiles", {
              sourceLayer: "transportation_name",
              filter: [
                "any",
                ["has", "name"],
                ["has", "name:latin"],
                ["has", "ref"],
              ],
            })
            .slice(0, 3e3);
          this.roadCacheAt = r;
        } catch (t) {
          return null;
        }
      let o = null,
        a = 1 / 0,
        s = 0;
      for (const r of this.roadCache) {
        const n = r.properties || {},
          c = n["name:fr"] || n["name:latin"] || n.name || "",
          h = n.ref || "";
        if (!c && !h) continue;
        const l =
          r.geometry?.type === "LineString"
            ? [r.geometry.coordinates]
            : r.geometry?.type === "MultiLineString"
              ? r.geometry.coordinates
              : [];
        for (const r of l)
          for (let n = 1; n < r.length; n++) {
            if (++s > 18e3) return o;
            const l = [r[n - 1][1], r[n - 1][0]],
              m = [r[n][1], r[n][0]],
              f = t.HC.project(e, l, m);
            if (f.meters > 22) continue;
            const d = Number.isFinite(i)
                ? Math.abs(t.HC.angleDelta(i, t.HC.bearing(l, m)))
                : 0,
              u = Math.min(d, 180 - d),
              p = f.meters + u * 0.2;
            if (p < a) {
              a = p;
              o = { name: String(c), ref: String(h).replace(/\s+/g, "") };
            }
          }
      }
      return o;
    }
    roadMatch(e, i, r) {
      if (
        !this.ready ||
        !t.HC ||
        !t.HCNavMotion ||
        !Number.isFinite(e.accuracy) ||
        e.accuracy > 35 ||
        !this.m.querySourceFeatures
      )
        return null;
      const o = Date.now(),
        a = t.HC;
      if (!this.snapRoads || o - this.snapRoadsAt > 1500)
        try {
          const t = this.m.querySourceFeatures("openmaptiles", {
              sourceLayer: "transportation",
            }),
            e = new Set(),
            i = [];
          let r = 0;
          for (const o of t) {
            const t = o.properties || {};
            if (
              ![
                "motorway",
                "trunk",
                "primary",
                "secondary",
                "tertiary",
                "minor",
                "street",
                "service",
              ].includes(t.class) ||
              t.subclass === "driveway" ||
              t.access === "no" ||
              t.access === "private"
            )
              continue;
            const s =
              o.geometry?.type === "LineString"
                ? [o.geometry.coordinates]
                : o.geometry?.type === "MultiLineString"
                  ? o.geometry.coordinates
                  : [];
            for (const t of s) {
              if (t.length < 2) continue;
              r += t.length;
              if (r > 24e3) break;
              const o = t
                .map((t) => t[0].toFixed(6) + "," + t[1].toFixed(6))
                .join(";");
              if (e.has(o)) continue;
              e.add(o);
              const s = t.map((t) => [t[1], t[0]]);
              i.push({
                key: o,
                route: { coordinates: s, cumulative: a.cumulative(s) },
              });
            }
            if (r > 24e3) break;
          }
          this.snapRoads = i;
          this.snapRoadsAt = o;
        } catch (t) {
          return null;
        }
      let s = null,
        n = 1 / 0;
      const c = Math.max(12, Math.min(30, e.accuracy * 1.5));
      const h = r
        ? [r, ...this.snapRoads.filter((t) => t.key !== r.key)]
        : this.snapRoads;
      for (const o of h) {
        const h = o.route,
          l = a.match(h, [e.lat, e.lon], null);
        if (l.meters > c) continue;
        const m = new t.HCNavMotion(h),
          f = m.pose(l.progress),
          d = Number.isFinite(i) ? Math.abs(a.angleDelta(i, f.heading)) : 0,
          u = d > 90,
          p = Math.min(d, 180 - d);
        if (e.speed >= 8 && p > 60) continue;
        const y = l.meters + p * 0.22 + (r && o.key !== r.key ? 4 : 0);
        if (y < n) {
          n = y;
          s = {
            ...o,
            progress: l.progress,
            reverse: u,
            meters: l.meters,
            pose: { ...f, heading: (f.heading + (u ? 180 : 0)) % 360 },
          };
        }
      }
      return s;
    }
    setAutoPerspective(t) {
      this.autoPerspective = t;
      this.m.easeTo({
        pitch: t ? this.pitchForZoom(this.m.getZoom()) : 0,
        duration: 300,
      });
      return this;
    }
    setView(t, e) {
      return this.writeCamera(() =>
        this.m.jumpTo({
          center: s(t),
          zoom: e,
          pitch: this.autoPerspective ? this.pitchForZoom(e, t[0]) : 0,
          padding: { top: 0, bottom: 0, left: 0, right: 0 },
        }),
      );
    }
    setNavView(t, e, i, r, o = null) {
      const a = this.pitchForZoom(e, t[0]);
      return this.writeCamera(() =>
        this.m.jumpTo({
          center: s(t),
          zoom: e,
          bearing: i,
          pitch: this.autoPerspective
            ? Number.isFinite(o)
              ? Math.min(a, Math.max(0, o))
              : a
            : 0,
          padding: r,
          retainPadding: false,
        }),
      );
    }
    setBearing(t) {
      this.m.setBearing(-t);
      return this;
    }
    setPitch(t, e = false) {
      if (e) this.m.jumpTo({ pitch: t });
      else this.m.easeTo({ pitch: t, duration: 250 });
      return this;
    }
    getZoom() {
      return this.m.getZoom();
    }
    getPitch() {
      return this.m.getPitch();
    }
    fitBounds(t, e = {}) {
      if (!t.length) return this;
      const r = new i.LngLatBounds();
      t.forEach((t) => r.extend(s(t)));
      const o = e.paddingTopLeft || [20, 20],
        a = e.paddingBottomRight || [20, 20],
        n = this.getSize();
      const c = Math.min(1, (n.y - 60) / Math.max(1, o[1] + a[1]));
      this.writeCamera(() =>
        this.m.fitBounds(r, {
          padding: { left: o[0], top: o[1] * c, right: a[0], bottom: a[1] * c },
          maxZoom: e.maxZoom || 17,
          duration: 0,
          bearing: 0,
          pitch: 0,
        }),
      );
      return this;
    }
    on(t, e) {
      if (t === "click")
        this.m.on("click", (t) =>
          e({ latlng: { lat: t.lngLat.lat, lng: t.lngLat.lng } }),
        );
      else this.m.on(t, e);
      return this;
    }
    getSize() {
      const t = this.m.getContainer();
      return { x: t.clientWidth, y: t.clientHeight };
    }
    panBy(t) {
      this.m.panBy(t, { duration: 0 });
      return this;
    }
    removeLayer(t) {
      t.remove();
      return this;
    }
    labelLayer() {
      return this.m
        .getStyle()
        .layers.find(
          (t) => t.type === "symbol" && !t.id.startsWith("road_one_way"),
        )?.id;
    }
  }
  class h {
    constructor(t, e = {}) {
      const r = e.icon || {},
        o = document.createElement("div");
      o.className = r.className || "";
      o.innerHTML = r.html || "";
      if (r.iconSize) {
        o.style.width = r.iconSize[0] + "px";
        o.style.height = r.iconSize[1] + "px";
      }
      this.marker = new i.Marker({
        element: o,
        anchor: "center",
        rotationAlignment: e.rotateWithView ? "map" : "viewport",
        pitchAlignment: e.rotateWithView ? "map" : "viewport",
      }).setLngLat(s(t));
    }
    addTo(t) {
      this.marker.addTo(t.m);
      return this;
    }
    setLatLng(t) {
      this.marker.setLngLat(s(t));
      return this;
    }
    setRotation(t) {
      this.marker.setRotation((t * 180) / Math.PI);
      return this;
    }
    remove() {
      this.marker.remove();
    }
  }
  class l {
    constructor() {
      this.items = [];
    }
    addTo(t) {
      this.map = t;
      this.items.forEach((e) => e.addTo(t));
      return this;
    }
    addLayer(t) {
      this.items.push(t);
      if (this.map) t.addTo(this.map);
      return this;
    }
    clearLayers() {
      this.items.forEach((t) => t.remove());
      this.items = [];
      return this;
    }
    remove() {
      this.clearLayers();
    }
  }
  class m {
    constructor(t, e = {}, i = false) {
      this.points = t;
      this.options = e;
      this.circle = i;
      this.id = "hc-overlay-" + ++r;
      this.handlers = [];
    }
    addTo(t) {
      this.map = t;
      t.items.add(this);
      if (t.ready) this.draw();
      return this;
    }
    data() {
      if (!this.circle) return n("LineString", this.points.map(s));
      const [t, e] = this.points,
        i = this.options.radius || 1,
        r = [];
      for (let o = 0; o <= 48; o++) {
        const a = (o / 48) * Math.PI * 2;
        r.push([
          e +
            (Math.cos(a) * i) /
              (111320 * Math.max(0.1, Math.cos((t * Math.PI) / 180))),
          t + (Math.sin(a) * i) / 111320,
        ]);
      }
      return n("Polygon", [r]);
    }
    draw() {
      if (!this.map) return;
      const t = this.map.m;
      if (t.getSource(this.id)) {
        t.getSource(this.id).setData(this.data());
        return;
      }
      t.addSource(this.id, { type: "geojson", data: this.data() });
      const e = this.map.labelLayer(),
        i = this.options.weight || 4,
        r = this.options.adaptiveWeight ? a(i) : this.options.weight || 1,
        o = this.options.adaptiveWeight ? a(i, true) : i + 3;
      if (this.circle)
        t.addLayer(
          {
            id: this.id + "-fill",
            source: this.id,
            type: "fill",
            paint: {
              "fill-color": this.options.color || "#2455ff",
              "fill-opacity": this.options.fillOpacity ?? 0.08,
            },
          },
          e,
        );
      else
        t.addLayer(
          {
            id: this.id + "-halo",
            source: this.id,
            type: "line",
            layout: { "line-cap": "round", "line-join": "round" },
            paint: {
              "line-color": this.options.haloColor || "#ffffff",
              "line-width": o,
              "line-opacity": this.options.opacity ?? 1,
            },
          },
          e,
        );
      t.addLayer(
        {
          id: this.id,
          source: this.id,
          type: "line",
          layout: { "line-cap": "round", "line-join": "round" },
          paint: {
            "line-color": this.options.color || "#2455ff",
            "line-width": r,
            "line-opacity": this.options.opacity ?? 1,
          },
        },
        e,
      );
      this.handlers.forEach(([e, i]) => t.on(e, this.id, i));
      this.map.raiseTraffic();
    }
    on(t, e) {
      this.handlers.push([t, e]);
      if (this.map?.ready && this.map.m.getLayer(this.id))
        this.map.m.on(t, this.id, e);
      return this;
    }
    setLatLng(t) {
      this.points = t;
      if (this.map?.ready) this.draw();
      return this;
    }
    setRadius(t) {
      this.options.radius = t;
      if (this.map?.ready) this.draw();
      return this;
    }
    bringToFront() {
      if (this.map?.ready) {
        const t = this.map.m,
          e = this.map.labelLayer();
        for (const i of [this.id + "-fill", this.id + "-halo", this.id])
          if (t.getLayer(i)) t.moveLayer(i, e);
        this.map.raiseTraffic();
      }
      return this;
    }
    remove() {
      if (!this.map) return;
      const t = this.map.m;
      this.handlers.forEach(([e, i]) => t.off(e, this.id, i));
      for (const e of [this.id, this.id + "-fill", this.id + "-halo"])
        if (t.getLayer(e)) t.removeLayer(e);
      if (t.getSource(this.id)) t.removeSource(this.id);
      this.map.items.delete(this);
      this.map = null;
    }
  }
  t.L = {
    map: (i) => {
      try {
        return new c(i);
      } catch (r) {
        t.L = e;
        t.HCVectorUnavailable = true;
        document.getElementById(i).innerHTML = "";
        return e.map(i, {
          zoomControl: false,
          rotate: true,
          bearing: 0,
          rotateControl: false,
          touchRotate: false,
        });
      }
    },
    tileLayer: (i, r) => {
      if (t.HCVectorUnavailable) return e.tileLayer(i, r);
      return {
        addTo() {
          return this;
        },
        on() {
          return this;
        },
      };
    },
    layerGroup: () => new l(),
    marker: (t, e) => new h(t, e),
    circle: (t, e) => new m(t, e, true),
    polyline: (t, e) => new m(t, e),
    divIcon: (t) => t,
    latLngBounds: (t) => t,
  };
  t.HCVectorMap = true;
})(window);
