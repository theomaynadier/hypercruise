'use strict';
const assert=require('assert/strict'),fs=require('fs'),path=require('path');
const assets=path.resolve(process.argv[2]||'app/assets');global.HC=require(assets+'/core.js');require(assets+'/nav-policy.js');require(assets+'/speed-limit.js');require(assets+'/toll-data.js');require(assets+'/toll-cost.js');require(assets+'/route-selector.js');require(assets+'/reroute-policy.js');
const P=require(assets+'/local-planner.js'),C=HC,data=JSON.parse(fs.readFileSync('tests/fixtures/cycle13/hc-fast-v130.json')),base=P.route(data,'Compromis',C.defaults,'compromise'),a=base.coordinates[0],b=base.coordinates.at(-1),from={lat:a[0],lon:a[1]},to={lat:b[0],lon:b[1]},legacy={timeWeight:0,nogo:'.15,43.2,150',kind:'local_mix'};
const calls=[];let failCorridor=false;
async function native(kind,p){if(kind==='localBegin')return {session:'unit'};if(kind==='localEnd')return {};calls.push(p);if(p.op==='corridor'&&failCorridor)return {status:'error',error:'Corridor devenu inaccessible',routes:[]};return {status:'ok',evaluation:p.op==='corridor'?'native-complete-legs':'standard',routes:[{name:p.tag,data:JSON.parse(JSON.stringify(data))}]};}
(async()=>{
 const planner=P.create(native),first=await planner.reroute(from,to,C.defaults,false,123,'compromise',legacy);
 assert.equal(first.mode,'compromise');assert.equal(first.selectionRole,'compromise');assert.equal(first.rank,'orange');assert.equal(first.routingStrategy.timeWeight,8);assert.equal(first.routingStrategy.nogo,'');assert.equal(calls[0].heading,123);assert(calls.every(p=>p.mode==='compromise'&&p.timeWeight===8&&p.nogo===''));
 await planner.reroute(from,to,C.defaults,false,123,'compromise',first.routingStrategy);
 assert(calls.every(p=>p.mode==='compromise'&&p.timeWeight===8),'second recalculation retains actual objective');
 failCorridor=true;const fallback=await planner.reroute(from,to,C.defaults,false,123,'compromise',legacy,{route:base,progress:0});
 assert(calls.some(p=>p.op==='corridor'));assert.equal(fallback.mode,'compromise');assert.equal(fallback.rerouteContinuity.preserved,false);assert.equal(fallback.rerouteContinuity.fallbackReason,'Corridor devenu inaccessible');assert.equal(fallback.routingStrategy.timeWeight,8);
 // A fresh traffic bypass can be cheaper yet take much longer. Compromis
 // must compare both time and money, not silently pick a fuel-only objective.
 let applies=0;const traffic={enabled:()=>true,refresh:async()=>{},avoid:()=>['1,43,100'],apply(r){applies++;r.seconds=applies===1?10000:16000;r.nativeFuel.liters=applies===1?20:19;}};
 const balanced=await P.create(native,traffic).reroute(from,to,C.defaults,false,123,'compromise',legacy);assert.equal(applies,2);assert.equal(balanced.seconds,10000,'small fuel saving does not justify 100 extra minutes');assert.equal(balanced.mode,'compromise');
 console.log('PASS actual planner contract: legacy-zero fix, stable heading, second reroute, failed continuity → balanced fallback, fresh traffic bypass rejected on time/cost');
})().catch(e=>{console.error(e);process.exitCode=1;});
