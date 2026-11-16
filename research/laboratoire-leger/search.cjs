'use strict';
// Research model: nonnegative additive edge costs, explicit turns/tickets/families.
// This module is independent of the production physics and does not route on France.
function checked(graph){
 const nodes=[...new Set([graph.start,graph.goal,...graph.edges.flatMap(e=>[e.from,e.to])])];
 const index=new Map(nodes.map((v,i)=>[v,i])),adj=new Map(nodes.map(v=>[v,[]]));
 for(const e of graph.edges){for(const m of ['normal','eco'])if(!e[m]||!(e[m].time>0)||!(e[m].cost>=0))throw Error('Invalid cost');adj.get(e.from).push(e);}
 return {graph,index,adj,blocked:new Set(graph.turns||[])};
}
function next(ctx,label,e,mode){
 if(e.blocked||ctx.blocked.has(label.previous+'>'+e.id))return null;
 const bit=1n<<BigInt(ctx.index.get(e.to));if(label.visited&bit)return null;
 let ticket=label.ticket,cost=e[mode].cost;
 if(e.enter){if(ticket)return null;ticket=e.enter;}
 if(e.exit){if(!ticket)return null;const fare=ctx.graph.tariffs?.[ticket+'>'+e.exit];if(!Number.isFinite(fare)||fare<0)return null;cost+=fare;ticket='';}
 return {node:e.to,previous:e.id,ticket,family:label.family||e.family||'',time:label.time+e[mode].time,cost:label.cost+cost,visited:label.visited|bit,path:[...label.path,e.id]};
}
function initial(ctx){return {node:ctx.graph.start,previous:'',ticket:'',family:'',time:0,cost:0,visited:1n<<BigInt(ctx.index.get(ctx.graph.start)),path:[]};}
function key(l){return JSON.stringify([l.node,l.previous,l.ticket,l.family]);}
function dominates(a,b){return a.time<=b.time&&a.cost<=b.cost&&(a.visited&b.visited)===a.visited;}
class Heap{
 constructor(){this.a=[];}
 push(x){let i=this.a.length;this.a.push(x);while(i){let p=(i-1)>>1;if(this.a[p].cost<=x.cost)break;this.a[i]=this.a[p];i=p;}this.a[i]=x;}
 pop(){if(!this.a.length)return null;const r=this.a[0],x=this.a.pop();if(this.a.length){let i=0;while(i*2+1<this.a.length){let c=i*2+1;if(c+1<this.a.length&&this.a[c+1].cost<this.a[c].cost)c++;if(this.a[c].cost>=x.cost)break;this.a[i]=this.a[c];i=c;}this.a[i]=x;}return r;}
}
function frontier(graph,mode,{cap=Infinity,maxLabels=100000}={}){
 const ctx=checked(graph),heap=new Heap(),labels=new Map(),goals=[],stats={generated:1,expanded:0,dominated:0};
 const start=initial(ctx);heap.push(start);labels.set(key(start),[start]);
 while(heap.a.length){
  const l=heap.pop();if(l.dead)continue;stats.expanded++;
  if(l.node===graph.goal){if(!l.ticket)goals.push(l);continue;}
  for(const e of ctx.adj.get(l.node)){
   const n=next(ctx,l,e,mode);if(!n||n.time>cap)continue;
   const k=key(n),list=labels.get(k)||[];
   if(list.some(x=>!x.dead&&dominates(x,n))){stats.dominated++;continue;}
   for(const x of list)if(!x.dead&&dominates(n,x))x.dead=true;
   if(++stats.generated>maxLabels)return {routes:goals,complete:false,stats};
   labels.set(k,[...list.filter(x=>!x.dead),n]);heap.push(n);
  }
 }
 return {routes:goals.filter(x=>!x.dead),complete:true,stats};
}
function enumerate(graph,mode){
 const ctx=checked(graph),routes=[];
 function visit(l){if(l.node===graph.goal){if(!l.ticket)routes.push(l);return;}for(const e of ctx.adj.get(l.node)){const n=next(ctx,l,e,mode);if(n)visit(n);}}
 visit(initial(ctx));return routes;
}
function pareto(routes){return routes.filter(b=>!Number.isFinite(b.cost)||!routes.some(a=>Number.isFinite(a.cost)&&a.family===b.family&&a.time<=b.time&&a.cost<=b.cost&&(a.time<b.time||a.cost<b.cost)));}
function select(normal,eco,{compRatio=1.25,ecoRatio=2,minGain=1,distinct=(a,b)=>a.family!==b.family}={}){
 normal=pareto(normal);eco=pareto(eco);
 const cmp=(a,b)=>a.time-b.time||(Number.isFinite(a.cost)?a.cost:Infinity)-(Number.isFinite(b.cost)?b.cost:Infinity)||a.path.join('|').localeCompare(b.path.join('|'));
 const fast=[...normal].sort(cmp)[0];if(!fast)return {cards:[],score:null};
 if(!Number.isFinite(fast.cost))return {cards:[{...fast,role:'fast'}],score:null,reason:'fastest-reference-price-unknown-financial-gains-not-certifiable'};
 const m=normal.filter(r=>Number.isFinite(r.cost)&&r.time<=fast.time*compRatio&&r.cost<=fast.cost-minGain&&distinct(r,fast));
 const e=eco.filter(r=>Number.isFinite(r.cost)&&r.time<=fast.time*ecoRatio&&r.cost<=fast.cost-minGain&&distinct(r,fast));
 const minM=Math.min(...m.map(r=>r.cost)),minE=Math.min(...e.map(r=>r.cost));let best;
 for(const M of m)for(const E of e){
  if(!distinct(M,E)||E.cost>M.cost-minGain)continue;
  const score=Math.max((M.cost-minM)/Math.max(100,minM),(E.cost-minE)/Math.max(100,minE));
  const rank=[score,M.time,E.time,M.cost,E.cost,M.path.join('|'),E.path.join('|')];
  if(!best||rank.some((x,i)=>x<best.rank[i]&&rank.slice(0,i).every((v,j)=>v===best.rank[j])))best={M,E,rank,score};
 }
 if(best)return {cards:[{...best.E,role:'eco'},{...best.M,role:'compromise'},{...fast,role:'fast'}],score:best.score};
 const E=[...e].sort((a,b)=>a.cost-b.cost||cmp(a,b))[0];
 return {cards:[...(E?[{...E,role:'eco'}]:[]),{...fast,role:'fast'}],score:null,reason:'three-useful-distinct-routes-not-found-in-this-pool'};
}
function solve(graph,options={}){
 const normal=frontier(graph,'normal',options),fast=[...normal.routes].sort((a,b)=>a.time-b.time||a.cost-b.cost)[0];
 const eco=frontier(graph,'eco',{...options,cap:fast?fast.time*(options.ecoRatio||2):Infinity});
 return {selection:select(normal.routes,eco.routes,options),complete:normal.complete&&eco.complete,normal,eco};
}
module.exports={frontier,enumerate,select,solve};
