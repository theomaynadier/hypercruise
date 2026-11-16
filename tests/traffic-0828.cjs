'use strict';
const fs=require('fs'),vm=require('vm'),assert=require('assert');
const nodes=new Map(),store=new Map(),timers=new Map();let clock=Date.now(),next=0,requested=[],rendered,resolveRequest;
const node=id=>{if(!nodes.has(id))nodes.set(id,{textContent:'',dataset:{},setAttribute(k,v){this[k]=v},showModal(){this.open=true}});return nodes.get(id)};
const context={console,Date,Math,Number,Map,Set,JSON,document:{getElementById:node},localStorage:{getItem:k=>store.get(k),setItem:(k,v)=>store.set(k,v)},setTimeout:(f,t)=>{timers.set(++next,{f,t});return next},clearTimeout:k=>timers.delete(k),setInterval:()=>0,clearInterval(){}};context.window=context;vm.createContext(context);vm.runInContext(fs.readFileSync('app/assets/traffic.js','utf8'),context);const T=context.HCTraffic;
const feature=(status='jam',observedAt=clock,coordinates=[1.42,43.64])=>({type:'Feature',geometry:{type:'Point',coordinates},properties:{status,observedAt,road:'A620',direction:'Nord',source:'DIR'}});
assert.equal(T.visible({features:[feature(),feature('slow'),feature('freeFlow'),feature('unknown'),feature('jam',clock-T.TTL-1),feature('jam',clock+120001),feature('jam',clock,[NaN,0]),{properties:{status:'jam'}}]},clock).features.length,1);
assert.equal(T.visible(null,clock).features.length,0);
const map={getTrafficBounds:()=>({west:1,south:43,east:2,north:44}),setTrafficData:d=>rendered=d,on:(n,f)=>map.move=f};
const request=(kind,p)=>{requested.push({kind,p});return new Promise(r=>resolveRequest=r)};
const controller=T.create({map,request,now:()=>clock});assert.equal(requested.length,1);assert.equal(requested[0].kind,'traffic');assert.deepEqual(Object.keys(requested[0].p).sort(),['east','north','south','west']);assert.equal(node('trafficRefresh').disabled,true);
async function settle(value){resolveRequest(value);await new Promise(r=>setImmediate(r));}
(async()=>{
 await settle({supported:true,measured:4,features:[feature()],sources:[{observedAt:clock}]});assert.equal(rendered.features.length,1);assert.equal(node('trafficButton').dataset.state,'alerts');assert.equal(node('trafficRefresh').disabled,false);
 node('trafficButton').onclick();assert(node('trafficDialog').open);map.onTrafficFeature(feature());assert(node('trafficSelected').textContent.includes('Bouchon · A620'));
 node('trafficEnabled').checked=false;node('trafficEnabled').onchange();assert.equal(rendered.features.length,0);assert.equal(store.get('hc.traffic'),'off');assert.equal(node('trafficStatus').textContent,'Trafic masqué');
 node('trafficEnabled').checked=true;node('trafficEnabled').onchange();assert.equal(requested.length,2);controller.pause();await settle({supported:true,measured:1,features:[feature()],sources:[{observedAt:clock}]});assert.equal(controller.getState().data,null,'background response discarded');
 controller.resume();assert.equal(requested.length,3);await settle({supported:false,measured:0,features:[],sources:[]});assert(node('trafficStatus').textContent.includes('Pas de couverture'));assert.equal(rendered.features.length,0);
 controller.refresh();await settle({supported:true,measured:1,features:[feature()],sources:[{observedAt:clock}]});clock+=T.TTL+1;controller.pause();controller.resume();assert.equal(rendered.features.length,0,'expired observations vanish before network response');await settle({supported:true,measured:0,features:[],sources:[]});assert(node('trafficStatus').textContent.includes('Aucune mesure récente'));
 controller.destroy();assert.equal(rendered.features.length,0);const count=requested.length;controller.refresh();assert.equal(requested.length,count);console.log('Traffic UI: freshness, deduplication, unknown data, switch, background, viewport-only requests and disposal PASS');
})().catch(e=>{console.error(e);process.exitCode=1});
