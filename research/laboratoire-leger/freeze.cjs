'use strict';
// One-time import of existing evidence. No native routing, requests or physics runs.
const fs=require('fs'),path=require('path'),crypto=require('crypto');
global.HC=require('../../app/assets/core.js');require('../../app/assets/route-selector.js');
const by=new Map(),conflicts=[],skipped=[];
for(const version of ['0842','0843']){
 const root='evidence/perf-'+version;
 for(const dir of fs.readdirSync(root,{withFileTypes:true}).filter(x=>x.isDirectory()).map(x=>path.join(root,x.name))){
  const file=path.join(dir,'metrics.json');if(!fs.existsSync(file))continue;
  const m=JSON.parse(fs.readFileSync(file));if(!m.target||!m.candidates?.length)continue;
  if(!by.has(m.target))by.set(m.target,new Map());const routes=by.get(m.target);
  for(const c of m.candidates){
   const names=[c.name+'-legal.json',c.name+'-v130.json',c.name+'.json',c.name.replace(/k\d+$/,'')+'.json'];let coordinates;
   for(const name of names){const p=path.join(dir,name);if(!fs.existsSync(p))continue;const r=JSON.parse(fs.readFileSync(p));const item=r.routes?.find(x=>x.name===c.name||x.name.startsWith(c.name+'-'))||r.routes?.[0];coordinates=item?.data?.features?.[0]?.geometry?.coordinates;if(coordinates)break;}
   if(!coordinates){skipped.push(file+':'+c.name);continue;}
   const hash=crypto.createHash('sha256').update(JSON.stringify(coordinates)).digest('hex').slice(0,20);
   const value={hash,km:c.km,localShare:c.localShare,coordinates,normal:{seconds:c.normal.seconds,liters:c.normal.liters,cents:c.normal.cost.complete?Math.round(c.normal.cost.totalEuros*100):null},eco:{seconds:c.eco.seconds,liters:c.eco.liters,cents:c.eco.cost.complete?Math.round(c.eco.cost.totalEuros*100):null},source:file,sourceName:c.name};
   const old=routes.get(hash);
   if(old&&(Math.abs(old.normal.seconds-value.normal.seconds)>2||Math.abs(old.eco.liters-value.eco.liters)>.001))conflicts.push({target:m.target,hash,old:old.source,new:file});
   if(!old)routes.set(hash,value);
  }
 }
}
const cases=[];let pairCount=0;
for(const [target,map]of by){
 const all=[...map.values()],comfortLimit=Math.max(.10,Math.min(...all.map(r=>r.localShare))+.05);
 const routes=all.filter(r=>r.localShare<=comfortLimit).map((r,i)=>({...r,id:target+'-'+i}));
 const distinct={},geometry=routes.map(r=>{const coordinates=r.coordinates.map(p=>[p[1],p[0]]);return {coordinates,cumulative:HC.cumulative(coordinates),km:r.km};});
 for(let i=0;i<routes.length;i++)for(let j=i+1;j<routes.length;j++){const different=HCSelector.distinct({active:geometry[i]},{active:geometry[j]});distinct[routes[i].id+':'+routes[j].id]=different;distinct[routes[j].id+':'+routes[i].id]=different;pairCount++;}
 cases.push({target,comfortLimit,excludedByFrozenComfortRule:all.length-routes.length,routes:routes.map(({coordinates,...r})=>r),distinct});
}
const data={scope:'Previously computed full thermal-model results, default Peugeot 306. Routes from restricted searches remain legal candidates under default unrestricted options. Not a new route search.',sourceVersions:['perf-0842','perf-0843'],cases,importDiagnostics:{pairCount,skipped,conflicts},limitations:['Geometric diversity and road comfort are frozen legacy rules, not newly validated criteria','Unknown toll totals remain null','No routes not previously measured can appear']};
fs.writeFileSync(path.join(__dirname,'frozen-candidates.json'),JSON.stringify(data,null,2));console.log(JSON.stringify({cases:cases.map(x=>[x.target,x.routes.length]),pairs:pairCount,skipped:skipped.length,conflicts:conflicts.length}));
