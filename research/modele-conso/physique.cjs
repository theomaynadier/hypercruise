// Reproduit les chiffres de docs/MOTEUR-MODES.md §1.4 et §2.5 : node research/modele-conso/physique.cjs
// Modèle actuel (cahier §4.1) : rendement constant. Coût en régime stabilisé et coût des relances.
const m=1300,g=9.81,Crr=0.012,k=0.39,Paux=700,EL=36e6,B=3.5,vref=75/3.6;
const eta=1e5*(m*g*Crr+k*vref**2+Paux/vref)/(B*EL);
const L100=(kmh)=>{const v=kmh/3.6;return (m*g*Crr+k*v*v+Paux/v)*1e5/(eta*EL)};
console.log('eta',eta.toFixed(4));
console.log('Régime stabilisé, modèle actuel (L/100 km, s/km) :');
for(const s of [30,40,50,60,70,80,90,100,110,120,130]) console.log(s, L100(s).toFixed(2), (3600/s).toFixed(0));
const vopt=Math.cbrt(Paux/(2*k));console.log('vitesse optimale du modèle actuel', (vopt*3.6).toFixed(1),'km/h');
// énergie cinétique d'une relance a→b, perdue au freinage
const relance=(a,b)=>0.5*m*((b/3.6)**2-(a/3.6)**2)/(eta*EL);
console.log('relance 50→80 :',relance(50,80).toFixed(4),'L ; 0→50 :',relance(0,50).toFixed(4),'L ; 0→80 :',relance(0,80).toFixed(4),'L ; 70→90',relance(70,90).toFixed(4));
// traversée de village : 1 km à 50 au lieu de 80, freinage 80→50 perdu, relance 50→80
const vill=(lenKm,vin,vout)=>{const dL=(L100(vin)-L100(vout))*lenKm/100+relance(vin,vout);const dt=lenKm*3600/vin-lenKm*3600/vout;return [dL,dt]};
let [dL,dt]=vill(1,50,80);console.log('village 1 km 50/80 : carburant',dL.toFixed(4),'L, temps +',dt.toFixed(0),'s');
[dL,dt]=vill(1,50,70);console.log('village 1 km 50/70 : carburant',dL.toFixed(4),'L, temps +',dt.toFixed(0),'s');
// arrêt complet (stop/feu) depuis 50 : perte cinétique + ralenti 15 s
console.log('feu rouge depuis 50 (15 s) :',(relance(0,50)+0.7/3600*15).toFixed(4),'L');
