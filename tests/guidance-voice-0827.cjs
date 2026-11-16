'use strict';
const A=require('node:assert/strict'),fs=require('fs'),V=require('../app/assets/guidance-voice.js');let checks=0;function check(f){f();checks++;}
const catalog=JSON.parse(fs.readFileSync('app/assets/voice/fr/catalog.json'));
for(const type of [8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27])for(const distance of [20,100,200,290,500,790]){
 const step={type,instruction:'Tournez vers Pau, avenue de Castres, route A64.',verbal_transition_alert_instruction:'Rue privée à lire : rue du Test'},cue=V.cue(step,distance,110,1,new Set());
 if(cue){check(()=>A(V.valid(cue.id)));check(()=>A(catalog.clips[cue.id]));check(()=>A(!/Pau|Castres|A64|Test|privée/.test(catalog.clips[cue.id].text)));}
}
for(let n=1;n<=8;n++)check(()=>A.equal(V.action({type:26,instruction:'Prends le rond-point, sortie '+n+'.'}),'round_'+n));
for(const instruction of ['Prenez le rond-point vers Pau','Prenez le rond-point, sortie 999.'])check(()=>A.equal(V.action({type:26,instruction}),'roundabout'));
check(()=>A.equal(V.action({type:26,roundabout_exit_count:3,instruction:'rue 7'}),'round_3'));
check(()=>A.equal(V.cue({type:4},200,100,2,new Set()),null));check(()=>A.equal(V.cue({type:999},100,100,2,new Set()),null));check(()=>A.equal(V.cue({type:10},NaN,100,2,new Set()),null));
const slow=new Set();check(()=>A.equal(V.cue({type:10},290,40,2,slow).id,'right_300'));check(()=>A.equal(V.cue({type:10},200,40,2,slow),null));check(()=>A.equal(V.cue({type:10},25,40,2,slow).id,'right_now'));check(()=>A.equal(V.cue({type:10},20,40,2,slow),null));
const fast=new Set();check(()=>A.equal(V.cue({type:15},790,110,3,fast).id,'left_800'));check(()=>A.equal(V.cue({type:15},500,110,3,fast),null));check(()=>A.equal(V.cue({type:15},190,110,3,fast).id,'left_200'));check(()=>A.equal(V.cue({type:15},60,110,3,fast).id,'left_now'));
for(const id of ['../private','right_900','round_99_now','right_now.ogg','https://test','constructor'])check(()=>A(!V.valid(id)));
const played=[];check(()=>A(V.play('right_now',{playGuidance:id=>played.push(id)})));check(()=>A.deepEqual(played,['right_now']));check(()=>A(!V.play('../bad',{playGuidance:id=>played.push(id)})));check(()=>A.equal(V.status('Tournez rue de Castres.'),null));check(()=>A.equal(V.status('Vous êtes arrivé à destination.'),'arrive'));
for(const [id,item] of Object.entries(catalog.clips)){check(()=>A(V.valid(id)));check(()=>A.equal(item.file,id+'.ogg'));}
console.log('PASS',checks,'voice mappings, private place-name exclusion, roundabout exits, city/motorway timing, duplicate suppression, bundled-only playback and complete catalog');
