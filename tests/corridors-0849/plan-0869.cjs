'use strict';
const cp=require('child_process'),fs=require('fs'),path=require('path'),readline=require('readline'),assert=require('assert');
const assets=path.resolve(process.env.ASSETS_DIR||'app/assets');
global.HC=require(assets+'/core.js');global.HCTollData=require(assets+'/toll-data.js');require(assets+'/toll-cost.js');require(assets+'/route-selector.js');
const P=require(assets+'/local-planner.js'),C=HC;
const cases={orthez:[43.463016,-.700294,43.506944,-.859081],valdurenque:[43.318243,-.356383,43.569792,2.308998],brive:[43.295,-.371,45.1588,1.5338],biarritz:[43.318243,-.356383,43.4833,-1.5586],urban:[43.318243,-.356383,43.2951,-.3708],arcachon:[43.295,-.371,44.661,-.774],bayonne:[43.295,-.371,43.4929,-1.4748],tarbes:[43.295,-.371,43.2333,.0833],gueret:[43.295,-.371,46.1696,1.8715],city:[43.295,-.371,43.325,-.33]};
const target=process.argv[2]||'brive',caseId=target+(process.env.FORCE_AXES?'_axes':'')+(process.env.NO_TOLLS?'_no_tolls':process.env.NO_HIGHWAYS?'_no_highways':process.env.EXTREME?'_extreme':'')+(process.env.ASSETS_DIR?'_apk':'');
const [lat,lon,endLat,endLon]=cases[target],from={lat,lon},to={lat:endLat,lon:endLon},profile={...C.defaults,forceMainAxes:!!process.env.FORCE_AXES,noTolls:!!process.env.NO_TOLLS,noHighways:!!process.env.NO_HIGHWAYS,extreme:!!process.env.EXTREME};
const child=cp.spawn('java',['-Xmx512m','-cp','build/session-0849/classes:tests/traffic-native/lib/json-20240303.jar','SessionRunner0849',path.resolve('build/session-0849/data'),path.resolve('app/assets')]);
let ready;const pending=[],opened=new Promise(r=>ready=r),jobs=[];
const die=e=>{for(const q of pending.splice(0))q.reject(e);};
readline.createInterface({input:child.stdout}).on('line',line=>{if(!line.startsWith('{'))return;let v=JSON.parse(line);if(v.ready)return ready();const q=pending.shift();if(!q)return;v.fatal?q.reject(Error(v.fatal)):q.resolve(v);});
child.stderr.on('data',x=>process.stderr.write(x));child.on('exit',code=>die(Error('Native closed '+code)));
const nativeRequest=(kind,payload)=>new Promise((resolve,reject)=>{pending.push({resolve,reject});child.stdin.write(JSON.stringify({kind,payload})+'\n');});
const request=async(kind,payload)=>{const start=performance.now(),r=await nativeRequest(kind,payload);if(kind==='localJob'){jobs.push({tag:payload.tag,op:payload.op,status:r.status,error:r.error,elapsedMs:performance.now()-start,input:payload});console.log(caseId,payload.tag,r.status,Math.round(performance.now()-start),r.error||'');}return r;};
const out='evidence/corridors-0869/'+caseId+(process.env.RUN_LABEL?'_'+process.env.RUN_LABEL:'');fs.mkdirSync(out,{recursive:true});
(async()=>{try{
 await opened;const planner=P.create(request),result=await planner.plan(from,to,profile,()=>{});
 assert(result.routes.length>0);const baseline=result.reference.route;assert(result.reference);if(profile.extreme){assert.equal(result.routes.length,1);assert.equal(result.routes[0].label,'Extremiling');assert.equal(result.routes[0].isBaseline,false);assert(result.diagnostics.extremiling);const x=result.diagnostics.extremiling;if(x.comparisonComplete)assert(x.selected.cost<=x.eco.cost+1e-9);}
 assert.equal(result.reference.route.seconds,baseline.seconds);
 for(const r of result.routes){assert(C.allowed(r,profile));assert(r.coordinates.length>1);assert(Number.isFinite(r.nativeFuel.liters));if(!profile.extreme)assert(r.seconds>=baseline.seconds-1e-6);if(r.selectionRole==='compromise'){assert.equal(r.mode,'compromise');assert.equal(r.plan.habitual,false);}}
 for(let i=0;i<result.routes.length;i++)for(let j=i+1;j<result.routes.length;j++)if(!profile.extreme)assert.notDeepStrictEqual(result.routes[i].coordinates,result.routes[j].coordinates);
 if(process.env.REROUTE){const mid=profile.extreme?result.routes[0]:result.routes.find(r=>r.selectionRole==='compromise');assert(mid);const nav=await planner.reroute(from,to,profile,false,90,mid.mode,mid.routingStrategy);if(profile.extreme){assert.equal(nav.label,'Extremiling');assert(nav.extremiling);}else{assert.equal(nav.mode,'compromise');assert.equal(nav.plan.habitual,false);}assert(C.allowed(nav,profile));fs.writeFileSync(out+'/reroute.json',JSON.stringify(nav));}
 const summary={caseId,elapsedMs:result.elapsedMs,cards:result.routes.map(r=>({role:r.selectionRole,name:r.selectionName,km:r.km,seconds:r.seconds,liters:r.nativeFuel.liters,axes:require(assets+'/main-axes.js').metrics(r),cost:(q=>({complete:q.complete,totalEuros:q.totalEuros,tollEuros:q.tollEuros}))(C.costBreakdown(r,profile))})),jobs,diagnostics:result.diagnostics};
 fs.writeFileSync(out+'/plan.json',JSON.stringify(result));fs.writeFileSync(out+'/metrics.json',JSON.stringify(summary,null,2));console.log('PASS',caseId,JSON.stringify({elapsedMs:result.elapsedMs,cards:summary.cards}));
 }finally{child.stdin.end();}})().catch(e=>{console.error(e);child.kill();process.exitCode=1;});
