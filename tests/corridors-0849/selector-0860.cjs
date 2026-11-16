'use strict';
const assert=require('assert');
const assets=require('path').resolve(process.env.ASSETS_DIR||'app/assets');global.HC=require(assets+'/core.js');const C=HC;
const oldCost=C.costBreakdown,oldFuel=C.consumption,oldDistinct=C.distinctCorridor;
C.costBreakdown=r=>({complete:r.price!==null,totalEuros:r.price});C.consumption=r=>({liters:r.nativeFuel.liters});C.distinctCorridor=(a,b)=>a.family!==b.family;
const S=require(assets+'/route-selector.js');
function candidate(name,legalTime,ecoTime,legalCost,ecoCost,offset){
 const coordinates=[[43,0],[43+offset,.1],[43+offset,.2],[43,.3]],common={family:name,coordinates,km:30,cumulative:[0,10000,20000,30000],roads:{status:'ready',segments:[{from:0,to:30000,km:30,roadClass:'primary'}]},nativeFuel:{liters:2},plan:{habitual:true}};
 return {name,D:30,normal:{...common,seconds:legalTime,price:legalCost},active:{...common,seconds:ecoTime,price:ecoCost}};
}
const fast=candidate('fast',100,120,100,90,.01),mid=candidate('middle',200,240,70,60,.02),eco=candidate('eco',330,400,50,40,.03);
let r=S.select([fast,mid,eco],{});assert.deepStrictEqual(r.cards.map(c=>[c.role,c.name]),[['economy','eco'],['compromise','middle'],['fast','fast']]);assert(r.cards[1].T>r.reference.normal.seconds*1.25);assert(r.cards[0].T>r.reference.normal.seconds*2);assert.equal(S.allowance(100,'compromise'),Infinity);
assert.equal(r.cards[1].active.mode,'compromise');assert.equal(r.cards[1].active.plan.habitual,false);
const clone=candidate('same-road-other-speed',180,220,70,60,.01);assert(!S.distinct(fast,clone));assert.equal(S.select([fast,clone],{}).cards.length,1);
r=S.select([fast],{extreme:true});assert.equal(r.cards.length,1);assert.equal(r.cards[0].role,'fast');
const unknown={...fast,name:'unknown',normal:{...fast.normal,seconds:90,price:null}};r=S.select([fast,mid,eco,unknown],{});assert.equal(r.cards.length,3);assert.equal(r.cards.filter(c=>c.role==='variant').length,2);assert.equal(r.reference.name,'unknown');
// There is no duration threshold even at 10x or 100x the reference.
const longMid=candidate('long-middle',2000,2400,70,60,.04),longEco=candidate('long-eco',9000,10000,50,40,.05);
r=S.select([fast,longMid,longEco],{});assert.equal(r.cards.length,3);assert.equal(r.cards.find(c=>c.role==='compromise').T,2000);
// No time benefit over Eco: show an honest gray variant rather than a saving.
const dominated=candidate('dominated',500,550,80,70,.06);r=S.select([fast,eco,dominated],{});assert.equal(r.cards.length,3);assert.equal(r.cards.find(c=>c.name==='dominated').role,'variant');
C.costBreakdown=oldCost;C.consumption=oldFuel;C.distinctCorridor=oldDistinct;
const xy=[[43,0],[43.03,.1],[43.01,.2],[43,.3]],split=[xy[0],[(xy[0][0]+xy[1][0])/2,(xy[0][1]+xy[1][1])/2],...xy.slice(1)];
const a={coordinates:xy,cumulative:C.cumulative(xy)},b={coordinates:split,cumulative:C.cumulative(split)};a.km=a.cumulative.at(-1)/1000;b.km=b.cumulative.at(-1)/1000;assert(!S.distinct({active:a},{active:b}));
console.log('PASS no +25%/x2/duration cap; actual time/cost middle; same-road speed variants rejected; Extremiling dedup; unknown-price variants retained; dominated middle labeled gray');
