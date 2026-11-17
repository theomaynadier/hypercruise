(function (root) {
  'use strict';
  function create(route, simulated, profile) {
    return {
      schema: 'hypercruise-drive-1',
      createdAt: new Date().toISOString(),
      simulated: !!simulated,
      profile: { ...profile },
      planned: {
        label: route.label,
        mode: route.mode,
        coordinates: route.coordinates,
        diagnostic: route.diagnostic,
        litersEstimated: root.HC?.consumption
          ? root.HC.consumption(route, profile).liters
          : route.nativeFuel?.liters,
        traffic: route.traffic
          ? {
              delaySeconds: route.traffic.delaySeconds,
              extraLiters: route.traffic.extraLiters,
              coverage: route.traffic.coverage,
              updatedAt: route.traffic.updatedAt,
            }
          : null,
      },
      fuelActualLiters: null,
      points: [],
      events: [],
    };
  }
  function append(session, p) {
    if (
      !session ||
      !Number.isFinite(p.lat) ||
      !Number.isFinite(p.lon) ||
      Math.abs(p.lat) > 90 ||
      Math.abs(p.lon) > 180 ||
      !Number.isFinite(p.time)
    )
      return false;
    let last = session.points.at(-1);
    if (last && p.time - last.time < 1000) return false;
    session.points.push({
      lat: p.lat,
      lon: p.lon,
      time: p.time,
      accuracy: p.accuracy ?? null,
      speed: p.speed ?? null,
      altitude: p.altitude ?? null,
      // Cap et fournisseur : indispensables pour rejouer un recalcul (tools/replay/drive.cjs).
      bearing: p.bearing ?? null,
      bearingAccuracy: p.bearingAccuracy ?? null,
      provider: p.provider ?? null,
    });
    return true;
  }
  function gpx(session) {
    let previous = null;
    const points = session.points
      .map((p) => {
        let gap = previous && p.time - previous.time > 30000;
        previous = p;
        return (
          (gap ? '</trkseg><trkseg>' : '') +
          '<trkpt lat="' +
          p.lat +
          '" lon="' +
          p.lon +
          '">' +
          (Number.isFinite(p.altitude) ? '<ele>' + p.altitude + '</ele>' : '') +
          '<time>' +
          new Date(p.time).toISOString() +
          '</time></trkpt>'
        );
      })
      .join('');
    return (
      '<?xml version="1.0" encoding="UTF-8"?><gpx version="1.1" creator="Hypercruise" xmlns="http://www.topografix.com/GPX/1/1"><metadata><desc>' +
      (session.simulated
        ? 'DEMONSTRATION SIMULEE'
        : 'Trace GPS personnelle, carburant non mesure par le GPS') +
      '</desc></metadata><trk><name>Hypercruise ' +
      (session.simulated ? 'DEMO' : 'GPS') +
      '</name><trkseg>' +
      points +
      '</trkseg></trk></gpx>'
    );
  }
  root.HCRecorder = { create, append, gpx };
  if (typeof module !== 'undefined') module.exports = root.HCRecorder;
})(typeof window !== 'undefined' ? window : globalThis);
