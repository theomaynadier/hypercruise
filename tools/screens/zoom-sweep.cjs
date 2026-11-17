// Balayage de zoom (13 à 18) dans l'aperçu, ville et grande route, avec trafic simulé (ralenti sur le
// tracé, bouchon sur une route voisine). Usage : npm run preview -- 8771, puis
// node tools/screens/zoom-sweep.cjs 8771 build/test-output/zoom
// Balayage de zoom dans l'app (aperçu) : guidage démo figé, caméra libre, trafic simulé (lent sur le tracé,
// bouchon sur une route voisine). Usage : node zoom-sweep.cjs <port> <préfixe>
const { chromium } = require('playwright');
const fs = require('fs');
(async () => {
  const [port, prefix] = process.argv.slice(2);
  const b = await chromium.launch({ executablePath: '/usr/bin/google-chrome', args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
  const p = await b.newPage({ viewport: { width: 390, height: 844 }, deviceScaleFactor: 1.5 });
  await p.goto('http://127.0.0.1:' + port + '/');
  await p.waitForFunction(() => typeof calculate === 'function');
  await p.evaluate(async () => {
    endpoints.origin = { lat: 43.318236, lon: -0.356401, label: 'Pau' };
    endpoints.destination = { lat: 43.4929, lon: -1.4748, label: 'Bayonne' };
    await calculate();
    document.getElementById('demo').click();
  });
  await p.waitForTimeout(3000);
  console.log('démo lancée');
  const places = await p.evaluate(() => {
    clearInterval(nav.timer);
    releaseNavigationCamera();
    const c = nav.route.coordinates, now = Date.now();
    const seg = (a, b) => c.slice(a, b).map((q) => [q[1], q[0]]);
    // Ville : index ~ 60 ; autoroute : premier point à > 110 km/h dans le tracé.
    const mw = nav.route.roads.segments.find((s) => s.roadClass === 'motorway' && s.km > 3) || {};
    const cum = nav.route.cumulative, segs = nav.route.roads.segments, kmScale = cum.at(-1) > segs.at(-1).to * 100 ? 1000 : 1, mid = (((mw.from || 0) + (mw.to || 0)) / 2) * kmScale;
    let iMw = cum.findIndex((x) => x >= mid);
    if (!(iMw > 50 && iMw < c.length - 50)) iMw = Math.floor(c.length * 0.3);
    const iCity = 60;
    const off = (pts, d) => pts.map(([lon, lat]) => [lon + d, lat + d * 0.6]);
    window.__traffic = {
      type: 'FeatureCollection',
      features: [
        { type: 'Feature', properties: { speedRatio: 0.45, observedAt: now }, geometry: { type: 'LineString', coordinates: seg(iCity - 6, iCity + 40) } },
        { type: 'Feature', properties: { speedRatio: 0.45, observedAt: now }, geometry: { type: 'LineString', coordinates: seg(iMw - 20, iMw + 40) } },
        { type: 'Feature', properties: { speedRatio: 0.2, observedAt: now }, geometry: { type: 'LineString', coordinates: off(seg(iCity - 6, iCity + 40), 0.0009) } },
        { type: 'Feature', properties: { speedRatio: 0.2, observedAt: now }, geometry: { type: 'LineString', coordinates: off(seg(iMw - 40, iMw + 40), 0.0012) } },
      ],
    };
    const set = map.setTrafficData.bind(map);
    map.setTrafficData = () => {}; // l'aperçu renvoie un relevé vide : on garde le trafic simulé
    map.setTrafficLab = () => set(window.__traffic);
    map.setTrafficLab();
    const bearing = (i) => { const a = c[i], b2 = c[Math.min(c.length - 1, i + 4)]; return (Math.atan2(b2[1] - a[1], b2[0] - a[0]) * -180) / Math.PI + 90; };
    return { city: [c[iCity][1], c[iCity][0], bearing(iCity)], mw: [c[iMw][1], c[iMw][0], bearing(iMw)] };
  });
  console.log('lieux', JSON.stringify(places));
  const shots = {};
  for (const [name, [lon, lat, br]] of Object.entries(places))
    for (const z of [13, 14, 15, 16, 17, 18]) {
      await p.evaluate(([lon, lat, br, z]) => void map.m.jumpTo({ center: [lon, lat], zoom: z, pitch: 45, bearing: br, padding: { top: 0, bottom: 0, left: 0, right: 0 } }), [lon, lat, br, z]);
      await p.evaluate(() => void map.setTrafficLab());
      await p.waitForTimeout(600);
      if (z === 13) console.log('trafic', await p.evaluate(() => [map.trafficData?.features.length, !!map.m.getLayer('hc-traffic-line'), map.m.queryRenderedFeatures({ layers: ['hc-traffic-line'] }).length]));
      await p.waitForFunction(() => map.m.areTilesLoaded(), null, { timeout: 30000, polling: 200 });
      await p.waitForTimeout(500);
      const f = `${prefix}-${name}-z${z}.png`;
      await p.screenshot({ path: f, clip: { x: 0, y: 210, width: 390, height: 420 } });
      (shots[name] ||= []).push([z, f]);
      console.log('ok', name, z);
    }
  for (const [name, list] of Object.entries(shots)) {
    const html = list.map(([z, f]) => `<div><div style="font:600 14px sans-serif;margin:2px">zoom ${z}</div><img src="data:image/png;base64,${fs.readFileSync(f).toString('base64')}" style="width:300px"></div>`).join('');
    await p.setContent(`<body style="margin:0;padding:8px;background:#e7e9ed;display:grid;grid-template-columns:repeat(3,300px);gap:8px">${html}</body>`);
    await p.waitForTimeout(300);
    await p.screenshot({ path: `${prefix}-${name}.png`, fullPage: true });
  }
  await b.close();
})().catch((e) => { console.error(e.message); process.exit(1); });
