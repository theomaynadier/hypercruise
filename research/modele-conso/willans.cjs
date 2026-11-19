// Reproduit le tableau de docs/MOTEUR-MODES.md §4.4 (ordres de grandeur, pas une calibration) : node research/modele-conso/willans.cjs
// Modèle « Willans » : carburant = (puissance roue/transmission + auxiliaires + frottements moteur(régime)) / rendement indiqué.
// Les frottements dépendent du régime, donc du rapport engagé : c'est ce qui manque au modèle à rendement constant.
const m=1300,g=9.81,Crr=0.012,k=0.39,Paux=700,EL=36e6,B=3.5;
const kmhPer1000=[8,15,23,31,40];   // 306 HDi, ordre de grandeur
const Vd=1.9e-3, etaT=0.92, rpmMin=1250;
const fmep=(n)=>(0.97+0.15*n/1000+0.05*(n/1000)**2)*1e5; // Pa, forme classique (Heywood), indicative
const rpmAt=(kmh)=>{for(let i=kmhPer1000.length-1;i>=0;i--){const r=kmh/kmhPer1000[i]*1000;if(r>=rpmMin)return r}return rpmMin};
const Pf=(kmh,etaI)=>{const v=kmh/3.6,n=rpmAt(kmh);const Pw=(m*g*Crr+k*v*v)*v/etaT;const Pfr=fmep(n)*Vd*n/120;return (Pw+Paux+Pfr)/etaI};
// calibrer etaI pour B à 75 km/h
const L100=(kmh,etaI)=>Pf(kmh,etaI)/(kmh/3.6)*1e5/EL;
let lo=0.1,hi=0.9;for(let i=0;i<60;i++){const mid=(lo+hi)/2;L100(75,mid)>B?lo=mid:hi=mid}
const etaI=(lo+hi)/2;console.log('rendement indiqué calibré',etaI.toFixed(3),'(physiquement plausible : 0.38–0.45 en diesel)');
const idle=(fmep(800)*Vd*800/120+Paux)/etaI*3600/EL;console.log('ralenti calculé',idle.toFixed(2),'L/h');
const cst=(kmh)=>{const eta=1e5*(m*g*Crr+k*(75/3.6)**2+Paux/(75/3.6))/(B*EL);const v=kmh/3.6;return (m*g*Crr+k*v*v+Paux/v)*1e5/(eta*EL)};
console.log('km/h  régime  Willans  actuel');
let best=[0,1e9];
for(const s of [30,40,50,60,70,80,90,100,110,120,130]){const w=L100(s,etaI);if(w<best[1])best=[s,w];console.log(String(s).padStart(4),String(Math.round(rpmAt(s))).padStart(7),w.toFixed(2).padStart(8),cst(s).toFixed(2).padStart(7))}
for(let s=40;s<=100;s+=1){const w=L100(s,etaI);if(w<best[1])best=[s,w]}
console.log('optimum Willans ≈',best[0],'km/h');
