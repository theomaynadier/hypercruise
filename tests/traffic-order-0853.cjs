'use strict';
const {chromium}=require('playwright'),{PNG}=require('pngjs'),http=require('http'),fs=require('fs'),path=require('path'),assert=require('assert');
const root=path.resolve(process.argv[2]||'app/assets'),out='evidence/navigation-0853';fs.mkdirSync(out,{recursive:true});
const html=`<!doctype html><style>html,body,#map{margin:0;width:100%;height:100%}</style><link rel="stylesheet" href="vendor/maplibre-gl.css"><div id="map"></div><script src="vendor/maplibre-gl-csp.js"></script><script>window.L={};window.HCMapStyle={version:8,sources:{},layers:[{id:'background',type:'background',paint:{'background-color':'#f8faf8'}}]};</script><script src="core.js"></script><script src="traffic-engine.js"></script><script src="route-traffic.js"></script><script src="map-adapter.js"></script><script>window.qaMap=L.map('map').setView([43.00075,-.37],15);</script>`;
const server=http.createServer((req,res)=>{if(req.url==='/'){res.setHeader('Content-Type','text/html');return res.end(html);}const p=path.resolve(root,'.'+req.url.split('?')[0]);if(!p.startsWith(root+'/'))return res.writeHead(403).end();try{res.setHeader('Content-Type',p.endsWith('.js')?'text/javascript':p.endsWith('.css')?'text/css':'application/octet-stream');res.end(fs.readFileSync(p));}catch(_){res.writeHead(404).end();}});
(async()=>{let browser;try{
 await new Promise(r=>server.listen(0,'127.0.0.1',r));browser=await chromium.launch({executablePath:process.env.HC_CHROME||chromium.executablePath(),args:['--no-sandbox','--disable-dev-shm-usage','--use-angle=swiftshader','--enable-unsafe-swiftshader']});
 const page=await browser.newPage({viewport:{width:393,height:852},deviceScaleFactor:1}),errors=[];page.on('pageerror',e=>errors.push(e.message));
 await page.route('https://appassets.androidplatform.net/tomtom-traffic/**',r=>r.fulfill({status:200,contentType:'application/vnd.mapbox-vector-tile',headers:{'Access-Control-Allow-Origin':'*'},body:Buffer.alloc(0)}));
 await page.goto('http://127.0.0.1:'+server.address().port);await page.waitForFunction(()=>qaMap.ready);
 await page.evaluate(()=>{
  window.qaData={type:'FeatureCollection',features:[43,43.0015].map((lat,i)=>({type:'Feature',properties:{status:i?'slow':'jam',speedRatio:i?.45:.2,observedAt:Date.now()},geometry:{type:'LineString',coordinates:[[-.375,lat],[-.365,lat]]}}))};
  window.qaRoutes=[];window.addQaRoutes=nav=>{qaRoutes.forEach(r=>r.remove());qaRoutes=[43,43.0015].map(lat=>L.polyline([[lat,-.375],[lat,-.365]],{color:nav?'#087dff':'#2455ff',weight:nav?12:7,adaptiveWeight:nav,routeTraffic:true,haloColor:nav?'#0753b8':'#ffffff'}).addTo(qaMap));};
  qaMap.setTrafficData(qaData);addQaRoutes(false);
 });
 const results=[];
 async function check(name,blue){console.log('Checking',name);
  const state=await page.evaluate(()=>{const ids=qaMap.m.getStyle().layers.map(l=>l.id),traffic=['hc-traffic-outline','hc-traffic-line','hc-traffic-halo','hc-traffic','hc-tomtom-outline','hc-tomtom-line'].filter(id=>ids.includes(id));return {ids,traffic,routeLayers:qaRoutes.flatMap(r=>[r.id+'-halo',r.id]),samples:[43,43.0015].map(lat=>qaMap.m.project([-.37,lat]))};});
  for(const t of state.traffic)for(const r of state.routeLayers)assert(state.ids.indexOf(t)<state.ids.indexOf(r),`${name}: ${t} overlays ${r}`);
  await page.waitForTimeout(500);const png=PNG.sync.read(await page.screenshot()),pixels=[];
  // Center pixels of both a red and yellow section must belong to the route.
  for(const p of state.samples){const x=Math.round(p.x),y=Math.round(p.y),i=(y*png.width+x)*4,c=[...png.data.slice(i,i+3)];assert(c.every((v,j)=>Math.abs(v-blue[j])<12),`${name}: route center obscured at ${x},${y}: ${c}`);pixels.push(c);const expected=pixels.length===1?[237,66,77]:[245,158,36];let colorSeen=false;for(let dy=-24;dy<=24;dy++){const q=((y+dy)*png.width+x)*4,col=[...png.data.slice(q,q+3)];if(col.every((v,j)=>Math.abs(v-expected[j])<18))colorSeen=true;}assert(colorSeen,`${name}: traffic color is completely hidden under the blue route`);}
  results.push({name,trafficLayers:state.traffic,routeLayers:state.routeLayers,pixels});
 }
 await check('initial-traffic-before-routes',[36,85,255]);
 await page.evaluate(()=>{qaMap.setTrafficData(qaData);qaMap.setTomTomTraffic({generation:1,epoch:1});qaMap.setTrafficTileLoading(true);});await check('traffic-refresh-after-routes',[36,85,255]);
 await page.evaluate(()=>{qaRoutes[1].bringToFront();qaMap.setTomTomTraffic({generation:1,epoch:2});});await check('selected-route-and-tomtom-refresh',[36,85,255]);
 await page.evaluate(()=>{qaMap.setNavigationMode(true);qaMap.setNavView([43.00075,-.37],16,0,{},45);addQaRoutes(true);});await check('navigation-3d',[8,125,255]);
 await page.evaluate(()=>{qaMap.setTomTomTraffic(null);qaMap.setTrafficData({type:'FeatureCollection',features:[]});qaMap.setTrafficData(qaData);qaMap.setTomTomTraffic({generation:2,epoch:3});qaMap.setTrafficTileLoading(true);});await check('navigation-traffic-toggle',[8,125,255]);
 await page.evaluate(()=>qaMap.m.setStyle(HCMapStyle,{diff:false}));await page.waitForFunction(()=>qaMap.m.getLayer(qaRoutes[0].id)&&qaMap.m.getLayer('hc-tomtom-line'));await check('style-reload',[8,125,255]);
 await page.evaluate(()=>qaMap.setRouteTrafficVisible(false));await page.waitForTimeout(300);assert.equal(await page.evaluate(()=>qaMap.m.getSource(qaRoutes[0].id+'-traffic')._data.features.length),0);await page.evaluate(()=>qaMap.setRouteTrafficVisible(true));await check('traffic-band-restored',[8,125,255]);
 assert.deepStrictEqual(errors,[]);fs.writeFileSync(out+'/browser-order.json',JSON.stringify({assetRoot:root,checks:results,errors},null,2));console.log('PASS real MapLibre rendering: red and yellow bands visible beside the blue route center; public + TomTom layers, selection, refresh, toggle, 3D navigation and style reload');
 }finally{await browser?.close();server.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
