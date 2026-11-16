(function (e) {
  "use strict";
  function t(t, i, r) {
    return {
      schema: "hypercruise-drive-1",
      createdAt: new Date().toISOString(),
      simulated: !!i,
      profile: { ...r },
      planned: {
        label: t.label,
        mode: t.mode,
        coordinates: t.coordinates,
        diagnostic: t.diagnostic,
        litersEstimated: e.HC?.consumption
          ? e.HC.consumption(t, r).liters
          : t.nativeFuel?.liters,
        traffic: t.traffic
          ? {
              delaySeconds: t.traffic.delaySeconds,
              extraLiters: t.traffic.extraLiters,
              coverage: t.traffic.coverage,
              updatedAt: t.traffic.updatedAt,
            }
          : null,
      },
      fuelActualLiters: null,
      points: [],
      events: [],
    };
  }
  function i(e, t) {
    if (
      !e ||
      !Number.isFinite(t.lat) ||
      !Number.isFinite(t.lon) ||
      Math.abs(t.lat) > 90 ||
      Math.abs(t.lon) > 180 ||
      !Number.isFinite(t.time)
    )
      return false;
    let i = e.points.at(-1);
    if (i && t.time - i.time < 1e3) return false;
    e.points.push({
      lat: t.lat,
      lon: t.lon,
      time: t.time,
      accuracy: t.accuracy ?? null,
      speed: t.speed ?? null,
      altitude: t.altitude ?? null,
    });
    return true;
  }
  function r(e) {
    let t = null;
    const i = e.points
      .map((e) => {
        let i = t && e.time - t.time > 3e4;
        t = e;
        return (
          (i ? "</trkseg><trkseg>" : "") +
          '<trkpt lat="' +
          e.lat +
          '" lon="' +
          e.lon +
          '">' +
          (Number.isFinite(e.altitude) ? "<ele>" + e.altitude + "</ele>" : "") +
          "<time>" +
          new Date(e.time).toISOString() +
          "</time></trkpt>"
        );
      })
      .join("");
    return (
      '<?xml version="1.0" encoding="UTF-8"?><gpx version="1.1" creator="Hypercruise" xmlns="http://www.topografix.com/GPX/1/1"><metadata><desc>' +
      (e.simulated
        ? "DEMONSTRATION SIMULEE"
        : "Trace GPS personnelle, carburant non mesure par le GPS") +
      "</desc></metadata><trk><name>Hypercruise " +
      (e.simulated ? "DEMO" : "GPS") +
      "</name><trkseg>" +
      i +
      "</trkseg></trk></gpx>"
    );
  }
  e.HCRecorder = { create: t, append: i, gpx: r };
  if (typeof module !== "undefined") module.exports = e.HCRecorder;
})(typeof window !== "undefined" ? window : globalThis);
