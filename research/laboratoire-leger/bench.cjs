'use strict';
const fs=require('fs'),path=require('path'),crypto=require('crypto'),assert=require('assert'),{solve,enumerate,select}=require('./search.cjs');
const start=performance.now(),edge=(id,from,to,time,cost,extra={})=>({id,from,to,normal:{time,cost},eco:{time,cost},...extra});
const counter={start:'s',goal:'t',edges:[edge('A','s','t',120,4000,{family:'A'}),edge('B','s','t',150,3700,{family:'B'}),edge('C','s','t',240,2000,{family:'C'})]};
const ticket={start:'s',goal:'t',tariffs:{'A>X':1000,'B>X':100},edges:[edge('a','s','a',1,0,{enter:'A',family:'A'}),edge('b','s','b',2,200,{enter:'B',family:'B'}),edge('am','a','m',1,0),edge('bm','b','m',1,0),edge('mn','m','n',1,0),edge('exit','n','t',1,0,{exit:'X'})]};
const turn={start:'s',goal:'t',turns:['am>mt'],edges:[edge('sa','s','a',1,1,{family:'A'}),edge('sb','s','b',3,3,{family:'B'}),edge('am','a','m',1,1),edge('bm','b','m',1,1),edge('mt','m','t',1,1),edge('bad','s','t',1,0,{blocked:true,family:'bad'})]};
const shared={start:'s',goal:'t',edges:[edge('common','s','m',100,0),...counter.edges.map(e=>({...e,from:'m',normal:{time:e.normal.time-100,cost:e.normal.cost},eco:{time:e.eco.time-100,cost:e.eco.cost}}))]};
let seed=20261021;function rand(n){seed=(Math.imul(seed,1664525)+1013904223)>>>0;return seed%n;}
const graphs=[counter,ticket,turn,shared];
for(let k=0;k<500;k++){
 const n=7,edges=[];
 for(let i=0;i<n-1;i++)for(let j=i+1;j<n;j++)if(j===i+1||i===0&&j<=3||rand(4)===0){const time=1+rand(60),cost=1+rand(1000);edges.push(edge(i+'-'+j,String(i),String(j),time,cost,{...(i===0?{family:'via-'+j}:{}),eco:{time:time+rand(20),cost:Math.round(cost*(.6+rand(40)/100))}}));}
 if(k%10===0)edges.push(edge('cycle','4','2',4,3));
 graphs.push({start:'0',goal:String(n-1),edges});
}
// Independent exhaustive joint-selection oracle (cost/time ties need no path identity).
function oracleTriple(normal,eco){
 function clean(a){const out=[];for(const x of a){let beaten=false;for(const y of a)if(y.family===x.family&&y.time<=x.time&&y.cost<=x.cost&&(y.time<x.time||y.cost<x.cost)){beaten=true;break;}if(!beaten)out.push(x);}return out;}
 const n=clean(normal),e=clean(eco),fast=[...n].sort((a,b)=>a.time-b.time||a.cost-b.cost||a.path.join('|').localeCompare(b.path.join('|')))[0];
 const M=n.filter(x=>x.family!==fast.family&&x.time<=1.25*fast.time&&x.cost<fast.cost),E=e.filter(x=>x.family!==fast.family&&x.time<=2*fast.time&&x.cost<fast.cost);
 const bestM=Math.min(...M.map(x=>x.cost)),bestE=Math.min(...E.map(x=>x.cost));let best=Infinity,feasible=false;
 for(const m of M)for(const e of E)if(m.family!==e.family&&e.cost<m.cost){feasible=true;const regretM=(m.cost-bestM)/Math.max(100,bestM),regretE=(e.cost-bestE)/Math.max(100,bestE);best=Math.min(best,Math.max(regretM,regretE));}
 return {feasible,score:best,fast};
}
const oracles=[];
let tripleFeasible=0,totalLabels=0,oraclePaths=0;const signature=s=>s.cards.map(r=>[r.role,r.family,r.time,r.cost]);
for(const [index,g]of graphs.entries()){
 try {
 const normal=enumerate(g,'normal'),eco=enumerate(g,'eco'),oracle=select(normal,eco),actual=solve(g);
 const independent=oracleTriple(normal,eco);const fastResult=actual.selection.cards.find(x=>x.role==='fast');assert.equal(fastResult.time,independent.fast.time);assert.equal(fastResult.cost,independent.fast.cost);assert.equal(actual.selection.cards.length===3,independent.feasible,'Independent triple oracle '+index);if(independent.feasible)assert.equal(actual.selection.score,independent.score);oracles.push(oracle);
 assert(actual.complete,'Unexpected truncated search');assert.deepStrictEqual(signature(actual.selection),signature(oracle),'Oracle mismatch case '+index);assert.equal(actual.selection.score,oracle.score);
 if(oracle.cards.length===3)tripleFeasible++;totalLabels+=actual.normal.stats.generated+actual.eco.stats.generated;oraclePaths+=normal.length+eco.length;
 }catch(error){const dir=path.join(__dirname,'failures');fs.mkdirSync(dir,{recursive:true});fs.writeFileSync(path.join(dir,'case-'+index+'-'+Date.now()+'.json'),JSON.stringify({seed:20261021,index,graph:g,error:error.message},null,2));throw error;}
}
const c=solve(counter).selection;assert.equal(c.cards.length,3);assert(c.cards.some(x=>x.path[0]==='B'&&x.role==='compromise'));
const winners=new Set();for(const lambda of [0,.01,.05,.1,.15,.19,.25,.5,1,5,50])winners.add([...counter.edges].sort((a,b)=>(a.normal.cost/100+lambda*a.normal.time)-(b.normal.cost/100+lambda*b.normal.time))[0].id);
assert(!winners.has('B'));
const paths=solve(ticket).normal.routes;assert.equal(paths.find(x=>x.family==='B').cost,300);assert.equal(paths.find(x=>x.family==='A').cost,1000);
assert(!solve(turn).normal.routes.some(r=>r.path.includes('am')||r.path.includes('bad')));
assert.equal(solve(shared).selection.cards.length,3);
const unknown=select([{time:100,cost:null,family:'fast',path:['fast']},{time:120,cost:100,family:'slow',path:['slow']}],[]);assert.equal(unknown.cards[0].time,100);assert.equal(unknown.cards[0].cost,null);assert(unknown.reason.includes('unknown'));
assert.equal(solve(counter,{maxLabels:1}).complete,false,'Exhausted search must report incomplete');
const syntheticMs=performance.now()-start;
const sweepStart=performance.now(),sweep=[];
for(const cap of [8,16,32,64,128,1024,100000]){
 let completed=0,recovered=0,matches=0;const begin=performance.now();
 for(let i=0;i<graphs.length;i++){const r=solve(graphs[i],{maxLabels:cap}),o=oracles[i];if(r.complete){completed++;assert.deepStrictEqual(signature(r.selection),signature(o),'Complete capped search mismatch');}if(r.selection.cards.length===3&&o.cards.length===3)recovered++;if(JSON.stringify(signature(r.selection))===JSON.stringify(signature(o)))matches++;}
 sweep.push({maxLabels:cap,cases:graphs.length,completed,threeOffersRecovered:recovered,threeOffersPossible:tripleFeasible,matchingOracle:matches,ms:performance.now()-begin});
}
const sweepMs=performance.now()-sweepStart;let replay;
const frozen=path.join(__dirname,'frozen-candidates.json');
if(fs.existsSync(frozen)){
 const data=JSON.parse(fs.readFileSync(frozen)),cases=[];const t=performance.now();
 // Repeated cheap iterations: the physics, geometry and tariff calculations are frozen.
 const experiments=[];
 const capOptions=[3,6,12,Infinity],orders=['fastest','cheapest','mixed'];
 for(const order of orders)for(const limit of capOptions)for(const c of data.cases){
  const priced=c.routes.filter(r=>r.normal.cents!==null&&r.eco.cents!==null);
  const time=[...priced].sort((a,b)=>a.normal.seconds-b.normal.seconds),cost=[...priced].sort((a,b)=>a.normal.cents-b.normal.cents);let ordered;
  if(order==='fastest')ordered=time;else if(order==='cheapest')ordered=cost;else{ordered=[];for(let i=0;i<priced.length;i++)for(const r of [time[i],cost[i]])if(!ordered.includes(r))ordered.push(r);}
  const anchor=[...c.routes].sort((a,b)=>a.normal.seconds-b.normal.seconds)[0];
  const pool=[anchor,...ordered.filter(r=>r.id!==anchor.id)].slice(0,limit),candidate=r=>({path:[r.id],family:r.id,time:r.normal.seconds,cost:r.normal.cents});
  const normal=pool.map(candidate),eco=pool.map(r=>({...candidate(r),time:r.eco.seconds,cost:r.eco.cents}));
  const distinct=(a,b)=>a.family!==b.family&&c.distinct[a.family+':'+b.family]===true;
  const r=select(normal,eco,{minGain:25,distinct});
  const entry={target:c.target,order,limit:Number.isFinite(limit)?limit:'all',retained:pool.length,offers:r.cards.map(x=>({role:x.role,id:x.family,time:x.time,costCents:x.cost}))};experiments.push(entry);
  if(order==='fastest'&&limit===Infinity)cases.push({target:c.target,uniqueRoutes:c.routes.length,unknownPrices:c.routes.filter(r=>r.normal.cents===null||r.eco.cents===null).length,offers:entry.offers,status:r.cards.length===3?'three-offers-on-frozen-pool':'missing-candidates-or-prices-in-frozen-pool'});
 }
 replay={variants:experiments.length,cases,experiments,ms:performance.now()-t};
 fs.writeFileSync(path.join(__dirname,'real-variants.csv'),'target,order,limit,retained,offers\n'+experiments.map(x=>[x.target,x.order,x.limit,x.retained,x.offers.length].join(',')).join('\n')+'\n');

}
const result={scope:'Abstract additive research graph with turns, closed toll tickets and named corridor families; NOT the production thermal model',synthetic:{cases:graphs.length,oracleMatched:graphs.length,independentSelectionOracleMatched:graphs.length,tripleFeasible,tripleRecovered:tripleFeasible,oraclePaths,totalLabels,ms:syntheticMs},labelBudgetSweep:{ms:sweepMs,variants:sweep},counterexample:{weightedWinners:[...winners],newOffers:signature(c)},frozenReplay:replay,limitations:['Real replay cannot discover routes absent from its frozen pool','Synthetic correctness does not prove full-physics optimality or France-scale speed','Unknown toll prices are not assumed free','No APK or native routing calculation executed']};
result.reproducibility={seed:20261021,node:process.version,benchSha256:crypto.createHash('sha256').update(fs.readFileSync(__filename)).digest('hex'),searchSha256:crypto.createHash('sha256').update(fs.readFileSync(path.join(__dirname,'search.cjs'))).digest('hex'),frozenSha256:fs.existsSync(frozen)?crypto.createHash('sha256').update(fs.readFileSync(frozen)).digest('hex'):null};
result.process={totalMs:performance.now()-start,rssMiB:process.memoryUsage().rss/1048576};
fs.writeFileSync(path.join(__dirname,'label-budget-variants.csv'),'maxLabels,cases,completed,threeOffersRecovered,threeOffersPossible,matchingOracle,ms\n'+sweep.map(x=>Object.values(x).join(',')).join('\n')+'\n');
const history=path.join(__dirname,'history');fs.mkdirSync(history,{recursive:true});fs.writeFileSync(path.join(history,new Date().toISOString().replace(/[:.]/g,'-')+'-'+result.reproducibility.searchSha256.slice(0,8)+'.json'),JSON.stringify(result,null,2));
fs.writeFileSync(path.join(__dirname,'results.json'),JSON.stringify(result,null,2));
console.log(JSON.stringify({synthetic:result.synthetic,frozen:replay?{ms:replay.ms,variants:replay.variants,cases:replay.cases.map(c=>[c.target,c.uniqueRoutes,c.offers.length,c.unknownPrices])}:null},null,2));
