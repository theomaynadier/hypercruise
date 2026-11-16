'use strict';
const fs=require('fs'),vm=require('vm'),path=require('path'),assert=require('assert/strict');
const [before,after,report]=process.argv.slice(2);
function load(dir){const c={console,Math,JSON,Date,Number,Array,Map,Set};c.window=c;c.globalThis=c;vm.createContext(c);for(const f of ['core.js','toll-data.js','toll-cost.js','route-selector.js','speed-limit.js','mix-seeds.js','local-planner.js'])vm.runInContext(fs.readFileSync(path.join(dir,f),'utf8'),c,{filename:f,timeout:10000});return c;}
const a=load(before),b=load(after);let checks=0;
function same(name,fn){if(process.env.HYPER_TRACE)console.error(checks,name);let left,right;try{left=JSON.parse(JSON.stringify(fn(a)))}catch(e){left={error:e.message}}try{right=JSON.parse(JSON.stringify(fn(b)))}catch(e){right={error:e.message}}if(left&&left.error)throw Error('Baseline could not execute '+name+': '+left.error);assert.deepEqual(right,left,name);checks++;}
for(const key of ['HC','HCTolls','HCSelector','HCLocalPlanner'])same(key+' public exports',c=>Object.keys(c[key]).sort());
const plans=fs.readdirSync('tests/fixtures/mixed25').map(f=>JSON.parse(fs.readFileSync('tests/fixtures/mixed25/'+f)));
a.plans=structuredClone(plans);b.plans=structuredClone(plans);
for(const [pi,plan] of plans.entries())for(const override of [{},{noTolls:true},{noHighways:true},{extreme:true},{price:2.15,base:4,mass:1500}]){
 for(const [ri,r] of plan.routes.entries()){
  for(const op of ['costBreakdown','consumption','allowed'])same(`${pi}/${ri}/${JSON.stringify(override)}/${op}`,c=>c.HC[op](c.plans[pi].routes[ri],{...c.HC.defaults,...override}));
  same('savings',c=>c.HC.savings(c.plans[pi].routes[ri],c.plans[pi].reference,{...c.HC.defaults,...override}));
 }
 if(Object.keys(override).length===0)same('selector',c=>c.HCSelector.select(c.plans[pi].routes.map((r,i)=>{r=structuredClone(r);const step=Math.max(1,Math.floor(r.coordinates.length/80)),ids=[];for(let k=0;k<r.coordinates.length;k+=step)ids.push(k);if(ids.at(-1)!==r.coordinates.length-1)ids.push(r.coordinates.length-1);r.coordinates=ids.map(k=>r.coordinates[k]);r.cumulative=ids.map(k=>r.cumulative[k]);return {name:'r'+i,active:r,normal:r,balanced:r,D:r.km,L:r.nativeFuel.liters,T:r.seconds}}),{...c.HC.defaults,...override}));
 same('rules',c=>c.HC.rules({...c.HC.defaults,...override}));
}
for(const name of fs.readdirSync('tests/fixtures/tolls').filter(n=>n.endsWith('.json'))){
 const geo=JSON.parse(fs.readFileSync('tests/fixtures/tolls/'+name));if(!Array.isArray(geo.features))continue;
 same('native geometry adapter '+name,c=>c.HCLocalPlanner.route(structuredClone(geo),name,{...c.HC.defaults},'reference'));
}
const result={passed:true,checks,baseline:before,candidate:after,coverage:'public exports, costs, fuel, toll fixtures, mixed corridors, selector, fastest baseline, avoid options, extreme and changed calibration'};
fs.writeFileSync(report,JSON.stringify(result,null,2));console.log('PASS '+checks+' differential assertions');
