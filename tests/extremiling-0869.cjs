'use strict';
const assert=require('assert/strict'),fs=require('fs'),path=require('path');
const assets=path.resolve(process.argv[2]||'app/assets');
global.HC=require(assets+'/core.js');require(assets+'/toll-data.js');require(assets+'/toll-cost.js');require(assets+'/route-selector.js');
const X=require(assets+'/extreme-optimizer.js'),P=require(assets+'/local-planner.js'),C=HC,p={...C.defaults};
const base=JSON.parse(fs.readFileSync('tests/fixtures/evidence/corridors-0866/valdurenque/plan.json')).routes[0];
function route(liters,seconds,id,roadClass='primary'){
 const r=JSON.parse(JSON.stringify(base));for(const k of Object.keys(r))if(k.startsWith('_'))delete r[k];
 Object.assign(r,{seconds,originalSeconds:seconds,toll:false,tollEvents:[],mode:'eco'});r.nativeFuel.liters=liters;r.coordinates=r.coordinates.map(q=>[q[0]+id*.0001,q[1]]);r.roads.toll=false;r.roads.segments=r.roads.segments.map(s=>({...s,toll:false,roadClass,narrow:false}));return r;
}
let checks=0;function check(v,label){assert(v,label);checks++;}
// 0.8.90 (règle de Théo, docs/MOTEUR-MODES.md §4.9) : un corridor moins cher doit rapporter ≥ 5 €/h face à Éco.
// L'ancien cas (8 L à 13 000 s : 3,50 € pour 50 min, 4,2 €/h) est maintenant refusé ; 11 000 s (12,6 €/h) est retenu.
const eco=route(10,10000,0),duplicates=Array.from({length:5},()=>({...eco})),lessFuel=route(8,11000,1),slowLessFuel=route(8,13000,8),second=route(9,12000,2),fourth=route(9.5,11000,3),fifth=route(9.6,10500,4),sixth=route(9.7,10400,5),closed=route(1,3000,6);closed.traffic={closedAhead:true};
let seeds=X.seeds([...duplicates,eco,second,fourth,fifth,sixth,lessFuel,closed],eco,p);
check(seeds[0]===eco,'Eco replay first');check(seeds.includes(lessFuel),'fuel frontier replayed beyond first three');check(seeds.length===6,'six distinct candidates available');check(!seeds.includes(closed),'closed candidate not replayed');check(new Set(seeds.map(r=>JSON.stringify(r.coordinates))).size===seeds.length,'duplicate geometry does not waste replays');
const shortcut=route(2,9000,7,'residential');check(!X.seeds([eco,shortcut],eco,{...p,forceMainAxes:true}).includes(shortcut),'strong main axes retained');
const selected=X.choose([eco,second,lessFuel],eco,p);check(selected.route===lessFuel,'already evaluated cheaper Eco corridor eligible');check(X.choose([eco,slowLessFuel],eco,p).route===eco,'cheaper corridor at 4.2 EUR/h refused (Theo rule 0.8.90)');check(selected.diagnostic.drivingPolicy==='eco','Eco allure reported truthfully for existing cheaper corridor');
lessFuel.mode='extreme';check(X.choose([lessFuel],eco,p).diagnostic.drivingPolicy==='adaptive-70','adaptive allure distinguished');
const data=JSON.parse(fs.readFileSync('tests/fixtures/cycle13/hc-fast-v130.json'));
async function contract(profile){
 const calls=[],originalChoose=X.choose;let candidateCount=0;
 const fixture=JSON.parse(JSON.stringify(data));if(profile.noHighways||profile.noTolls){for(const row of fixture.features[0].properties.messages.slice(1)){row[10]=row[10].replace(/barrier=toll_booth|highway=toll_gantry/g,'');row[9]=row[9].replace(/highway=\S+/g,'highway=primary').replace(/toll=\S+/g,'toll=no').replace(/motorroad=\S+/g,'motorroad=no');}}
 X.choose=(routes,...args)=>{candidateCount=routes.length;return originalChoose(routes,...args);};
 const native=async(kind,payload)=>{if(kind==='localBegin'){check(payload.profile.forceMainAxes===profile.forceMainAxes,'main axes native session preserved');return {session:'test'};}if(kind==='localEnd')return {};calls.push(payload);return {status:'ok',routes:[{name:payload.tag,data:JSON.parse(JSON.stringify(fixture))}]};};
 try{const planner=P.create(native),r=await planner.plan({lat:43.3,lon:-.37},{lat:43.5,lon:-1.5},{...p,...profile,extreme:true},()=>{});
 check(r.routes.length===1&&r.routes[0].label==='Extremiling','one correct Extremiling label');check(candidateCount>=2,'known Eco routes included alongside adaptive replays');
 check(calls.filter(x=>x.op==='fixed'&&x.drivingPolicy===2).length===1,'same adaptive geometry replayed only once');
 const hybrid=calls.filter(x=>x.tag.startsWith('hc-extremeHybrid'));
 check(hybrid.length===(profile.noTolls?0:2),'hybrid toll searches only when allowed');check(hybrid.every(x=>x.drivingPolicy===2&&x.timeWeight===0&&x.tollDisutility>0),'hybrid search retains fuel objective');
 if(profile.noTolls)check(calls.every(x=>x.toll),'no-toll on every search and evaluation');
 if(profile.noHighways)check(calls.every(x=>x.avoid),'no-motorway on every search and evaluation');
 check(r.diagnostics.extremiling.selected.cost<=r.diagnostics.extremiling.eco.cost+1e-9,'final cost cannot exceed Eco');
 return calls;
 }finally{X.choose=originalChoose;}
}
(async()=>{await contract({forceMainAxes:true,noHighways:false,noTolls:false});await contract({forceMainAxes:false,noHighways:true,noTolls:true});console.log('PASS '+checks+' Extremiling 0869 checks: distinct frontier seeds, all known corridors, honest driving policy, hybrid search, native flags and Eco cost safeguard');})().catch(e=>{console.error(e);process.exitCode=1;});
