'use strict';
const fs=require('fs'),path=require('path'),A=require('node:assert/strict'),base=path.resolve(process.env.HC_ASSETS||'app/assets');global.HC=require(base+'/core.js');const P=require(base+'/local-planner.js'),D=require(base+'/toll-data.js'),T=require(base+'/toll-cost.js'),R=require(base+'/toll-rules.js');let checks=0;function eq(a,b,n){A.equal(a,b,n);checks++}
const audit=JSON.parse(fs.readFileSync('tools/tolls/national-0862/data-audit.json'));eq(audit.resolvedLanes.length,24);eq(audit.remaining.length,0);eq(audit.quarantinedMinistryPoints.length,2);eq(D.coverage.exhaustive,false);
for(const row of audit.resolvedLanes)eq(D.stations.some(s=>s.osmNode===row.node&&s.key===row.key),true,'explicit lane identity');
const fixture=n=>P.route(JSON.parse(fs.readFileSync('tests/fixtures/evidence/france-0862/routes/'+n+'.json')),n,HC.defaults,'reference');
for(const [name,fee]of Object.entries({'A16-Boulogne-Amiens':11.5,'ALBEA-Yvetot':4.2,'ALBEA-Bolbec':6.1,'ALBEA-Havre':7.9,'Ollioules-Toulon':.9,'MontMarsan-Langon':9.5,'Reims-Ouest-Paris':12.6,'Reims-Nord-Paris':12.6,'Tarare-Est-Ferme':.9,'Tarare-Lyon':3.1})){
 const q=T.quote(fixture(name),{asOf:'2026-10-23'});eq(q.euros,fee,name);eq(q.complete,true,name);eq(q.charges.every(c=>c.source.startsWith('https://')),true,'source per charge');
}
const route={cumulative:[0,10000],seconds:0,roads:{segments:[]}},stamp=Date.parse('2026-10-26T11:00:00Z');
function bill(events,at=stamp){return R.evaluate(events.map((e,i)=>({...e,distance:i*5000,label:e.key})),route,{departureTime:at},D)}
for(const [exit,cents] of [['LE HAVRE / A131',990],['ST-ROMAIN-DE-COLBOSC',790],['BOLBEC',770],['FECAMP',610],['YVETOT / A150',420]])for(const reverse of [false,true]){
 const es=[{key:'A150|BOUVILLE',matrixNetwork:'SAPN29N'},{key:'SAPN|'+exit,matrixNetwork:'SAPN29N'}],q=bill(reverse?es.reverse():es);eq(q.error,null,'joint ticket');eq(q.charges.length,1,'no double charging');eq(q.charges[0].cents,cents,'operator published cell');
}
eq(bill([{key:'A150|BOUVILLE',matrixNetwork:'SAPN29N'}]).charges.length,0,'isolated ticket origin is never a flat fare');
for(let minute=0;minute<7*1440;minute+=15){const at=Date.parse('2026-10-26T00:00:00+01:00')+minute*60000,t=R.parisTime(at);for(const facility of ['barrier','lateral']){
 const label=facility==='lateral'?'Latérale':'Barrière',rows=D.timeSchedules.A355.filter(r=>r.Trajet?.includes(label)&&R.scheduleMatch(r['plage horaire'],t));eq(rows.length,1,facility+' schedule has no gap or overlap');const q=bill([{key:'A355|'+facility,kind:'open',schedule:'A355',scheduleFacility:facility}],at);eq(q.error,null,'schedule billable');eq(q.charges[0].cents,Math.round(Number(rows[0].Tarif_TTC.replace(',','.'))*100),'exact tariff cell');}}
// Operator matrix destinations distinguish the A13 interchange from the A29
// bridge approach: Caen to La Rivière-Saint-Sauveur is 5.70, not 4.20.
for(const [from,to,cents]of [['CAEN','LA RIVIÈRE-SAINT-SAUVEUR',570],["PONT L'EVÊQUE, DEAUVILLE (A132)",'LA RIVIÈRE-SAINT-SAUVEUR',150],['POISSY / ORGEVAL','LA RIVIÈRE-SAINT-SAUVEUR',1380]])eq(bill([{key:'SAPN|'+from,matrixNetwork:'SAPN13'},{key:'SAPN|'+to,matrixNetwork:'SAPN13'}]).charges[0].cents,cents,'SAPN published bridge-approach cell');
for(const [node,cents]of [[12736555742,220],[12736955010,340],[13682107013,150]]){const st=D.stations.find(s=>s.osmNode===node);eq(bill([st]).charges[0].cents,cents,'published isolated gantry amount');}
eq(T.quote(fixture('Caen-Honfleur'),{asOf:'2026-10-23'}).cents,220,'actual exit at Dozulé then free roads');
const main=T.quote(fixture('A355-Nord-Sud'),{departureTime:stamp}),side=T.quote(fixture('A355-Lateral-Sud'),{departureTime:stamp});eq(main.charges[0].key,'A355|ITTENHEIM','main carriageway');eq(side.charges[0].key,'A355|ITTENHEIM-LATERAL','lateral lane');eq(main.euros,side.euros*2,'independent grids, same time band');
const open=D.stations.find(s=>s.key==='A89|OPEN|TARARE-EST'),closed=D.stations.find(s=>s.key==='A89|TARARE EST F');eq(open.kind,'open');eq(open.cents,180);eq(closed.kind,'closed');
// A perfectly aligned current OSM booth on a paid road can be recognized even
// if other native toll nodes exist further away; an unknown node stays unknown.
const st=D.stations.find(s=>s.key==='ESC|OPEN|OLLIOULES'),coordinates=[[st.lat,st.lon-.002],[st.lat,st.lon+.002]],cumulative=HC.cumulative(coordinates),total=cumulative.at(-1),r={coordinates,cumulative,seconds:20,roads:{status:'ready',segments:[{from:0,to:total,toll:true,roadClass:'motorway'}]},tollEvents:[]};eq(T.quote(r).cents,90,'exact current booth geometry');
for(const s of audit.quarantinedMinistryPoints){const coords=[[s.lat,s.lon-.001],[s.lat,s.lon+.001]],cum=HC.cumulative(coords);eq(T.quote({coordinates:coords,cumulative:cum,seconds:20,roads:{status:'ready',segments:[{from:0,to:cum.at(-1),toll:true,roadClass:'motorway'}]},tollEvents:[{point:[s.lat,s.lon],distance:cum.at(-1)/2}]}).euros,null,'conflicting point cannot charge another region');}
// A missing native tag at one known booth must not hide that charge merely
// because a different booth on the same route has a native tag.
const vm=require('vm'),sandbox={HCTollData:{...D,stations:[{key:'test-a',label:'Known A',lat:43,lon:0,osmNode:1,kind:'open',cents:90,source:'SANEF.pdf'},{key:'test-b',label:'Known B',lat:43.1,lon:0,osmNode:2,kind:'open',cents:140,source:'SANEF.pdf'}]},HCTollRules:R};vm.runInNewContext(fs.readFileSync(base+'/toll-cost.js','utf8'),sandbox);
const cc=[[42.999,0],[43,0],[43.1,0],[43.101,0]],cu=HC.cumulative(cc),missingTag={coordinates:cc,cumulative:cu,seconds:1200,roads:{status:'ready',segments:[{from:0,to:cu.at(-1),toll:true,roadClass:'motorway'}]},tollEvents:[{distance:cu[2],point:cc[2]}]};eq(sandbox.HCTolls.quote(missingTag).cents,230,'known booth without tag plus other native booth');
const unknownNative={...missingTag,tollEvents:[...missingTag.tollEvents,{point:[43.05,0],distance:cu.at(-1)/2}]};eq(sandbox.HCTolls.quote(unknownNative).euros,null,'unknown native booth is still unpriced');
console.log('PASS '+checks+' targeted checks: ALBEA/SAPN joint tickets both directions, 24 lane identities, A355 barrier/lateral schedules, Tarare, Reims, Ollioules, Boulogne and quarantine.');
