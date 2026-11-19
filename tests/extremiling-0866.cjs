'use strict';
const assert=require('assert/strict'),fs=require('fs'),path=require('path'),vm=require('vm');
const assets=path.resolve(process.argv[2]||'app/assets');
global.HC=require(assets+'/core.js');require(assets+'/toll-data.js');require(assets+'/toll-cost.js');
const X=require(assets+'/extreme-optimizer.js'),N=require(assets+'/nav-policy.js'),C=HC,p={...C.defaults};
const plan=JSON.parse(fs.readFileSync('tests/fixtures/evidence/corridors-0866/valdurenque/plan.json')),seed=plan.routes[0];
function variant(euros,seconds,extra={}){const r=JSON.parse(JSON.stringify(seed));r.seconds=seconds;r.originalSeconds=seconds;r.nativeFuel.liters=euros/p.price;r.isBaseline=false;r.toll=false;r.tollEvents=[];r.roads.toll=false;for(const s of r.roads.segments)s.toll=false;for(const key of Object.keys(r))if(key.startsWith('_'))delete r[key];return Object.assign(r,extra);}
let checks=0;function check(v,message){assert(v,message);checks++;}
// Exact reported failure: slower AND more expensive must never win.
const eco=variant(23.02,4*3600+29*60),bad=variant(23.11,5*3600+59*60);
let result=X.choose([bad,eco],eco,p);check(result.route===eco,'reported dominated Extremiling rejected');check(result.fallback,'Eco fallback disclosed');
for(const [euros,seconds] of [[23.02,21540],[24,17000],[24,13000],[23.019,21540]])check(X.choose([variant(euros,seconds)],eco,p).route===eco,'no slower costly or unrounded pseudo-saving');
// 0.8.90 (règle de Théo, docs/MOTEUR-MODES.md §4.9) : 1,52 € pour +23 min (4 €/h) est refusé ; pour +11 min (8,3 €/h) retenu.
const slowGood=variant(21.5,17500);check(X.choose([eco,slowGood],eco,p).route===eco,'saving at 4 EUR/h refused (Theo rule 0.8.90)');
const good=variant(21.5,16800);result=X.choose([eco,bad,good],eco,p);check(result.route===good,'actual lower cost and fuel accepted');check(result.diagnostic.extraSavingEuros>1.5,'reported real extra gain');
const faster=variant(23.02,14000);check(X.choose([faster,eco],eco,p).route===faster,'same cost faster route retained');
const traffic=variant(22,18000,{traffic:{closedAhead:true,extraLiters:0}});check(X.choose([traffic,eco],eco,p).route===eco,'closed route rejected');
const unknown=variant(20,18000);unknown.roads.toll=true;unknown.roads.segments[0].toll=true;check(!C.costBreakdown(unknown,p).complete,'unknown toll fixture');check(X.choose([unknown,eco],eco,p).route===eco,'unknown price cannot claim lower cost');check(X.choose([good,unknown],unknown,p).route===unknown,'unknown baseline keeps comparison uncertain');
const paid=JSON.parse(JSON.stringify(plan.routes.at(-1)));check(!C.allowed(paid,{...p,noTolls:true}),'explicit no-toll constraint');check(X.choose([paid,eco],eco,{...p,noTolls:true}).route===eco,'no-toll preference respected');
check(C.rules({...p,extreme:true}).noHighways===false,'Extremiling does not silently forbid all motorways');check(C.rules({...p,extreme:true,noHighways:true}).noHighways,'independent no-highway preference preserved');
const adaptive={mode:'extreme',plan:{extreme:true},extremiling:{drivingPolicy:'adaptive-70'}};
check(N.target(130,adaptive,Infinity,true)===110,'Eco motorway target retained');check(N.target(90,adaptive,Infinity,false)===70,'regional target capped at 70');check(N.target(50,adaptive,Infinity,false)===50,'local speed limit respected');check(N.target(80,adaptive,25,false)===25,'roundabout comfort cap retained');
for(const row of JSON.parse(fs.readFileSync('tests/fixtures/extremiling-0866/ordinary-policy-0865.json'))){check(JSON.stringify(C.rules({...p,noHighways:row.noHighways,noTolls:row.noTolls}))===JSON.stringify(row.rules),'ordinary mode policy unchanged');}
console.log('PASS '+checks+' checks: reported dominated route, true gains, fallback, unknown tolls, closures, independent restrictions, adaptive speed targets, unchanged ordinary policies');
