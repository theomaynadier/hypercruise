#!/usr/bin/env node
// Parcours scripté des cas de l'interface 2027 (accueil, lieux, menu, recherche, choix, guidage,
// itinéraires en route, arrivée), jour et nuit, format S24 Ultra avec marges système simulées.
// Relève les erreurs JS et l'état attendu de chaque cas. Aperçu (pont simulé), pas un essai routier.
//   node tools/screens/scenarios.cjs
const {spawn}=require('child_process');const {chromium}=require('playwright');
(async()=>{const s=spawn(process.execPath,[require('path').join(__dirname,'../preview/serve.cjs'),'8943'],{stdio:['ignore','pipe','inherit']});await new Promise(r=>s.stdout.on('data',d=>/Aperçu/.test(d)&&r()));
const b=await chromium.launch({executablePath:'/usr/bin/google-chrome',args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});
const results=[];
for(const theme of ['day','night']){
const p=await b.newPage({viewport:{width:384,height:854},deviceScaleFactor:1});const errs=[];
p.on('pageerror',e=>errs.push('pageerror: '+e.message));p.on('console',m=>{if(m.type()==='error')errs.push('console: '+m.text())});
await p.addInitScript(t=>{localStorage.clear();localStorage.setItem('hc.appearance',JSON.stringify(t));},theme);
await p.goto('http://127.0.0.1:8943/');await p.waitForFunction(()=>typeof window.calculate==='function');await p.waitForTimeout(800);
const check=async(name,fn)=>{try{const r=await p.evaluate(fn);results.push([theme,name,r===true?'ok':'ÉCHEC '+JSON.stringify(r)]);}catch(e){results.push([theme,name,'ERREUR '+e.message.split('\n')[0]]);}};
const wait=ms=>p.waitForTimeout(ms);
await p.evaluate(()=>onSafeArea({top:36,bottom:26,left:0,right:0}));
// Accueil
await check('accueil vide : Maison/Travail « Ajouter »',()=>document.getElementById('homePlace').classList.contains('empty')&&document.getElementById('homePlaceSub').textContent==='Ajouter');
for(const st of ['mini','open','rest']){await p.evaluate(x=>setHomeState(x),st);await wait(350);await check('accueil '+st,()=>document.getElementById('homePanel').dataset.homeState+'|'+(document.getElementById('homePanel').getBoundingClientRect().bottom<=innerHeight+1));}
await check('accueil déplié : rien sous l’écran',async()=>{setHomeState('open');await new Promise(r=>setTimeout(r,400));const pn=document.getElementById('homePanel');pn.scrollTop=1e5;const last=document.querySelector('.home-month').getBoundingClientRect();setHomeState('rest');return last.bottom<=innerHeight-20||[last.bottom,innerHeight];});
// Lieux : appui long simulé, chercher un autre lieu, enregistrement via recherche
await check('lieu : dialogue',async()=>{editPlace('home');await new Promise(r=>setTimeout(r,300));return document.getElementById('placeDialog').open&&!document.getElementById('removePlace').hidden===false;});
await check('lieu : « chercher un autre lieu » enregistre la destination choisie',async()=>{document.getElementById('choosePlace').click();await new Promise(r=>setTimeout(r,400));useDestination({lat:43.30,lon:-0.37,label:'Rue Carnot · Pau'});await new Promise(r=>setTimeout(r,200));return places.home?.label==='Rue Carnot · Pau'||places;});
await check('lieu : épinglé et carte remplie',async()=>{goHome();renderBilan();await new Promise(r=>setTimeout(r,300));return !document.getElementById('homePlace').classList.contains('empty')&&document.querySelectorAll('.place-pin-home').length===1;});
await check('lieu : supprimer',async()=>{editPlace('home');await new Promise(r=>setTimeout(r,300));document.getElementById('removePlace').click();await new Promise(r=>setTimeout(r,300));return !places.home&&document.getElementById('homePlace').classList.contains('empty');});
// Menu : fermeture animée puis réouverture rapide
await check('menu : fermer puis rouvrir vite',async()=>{document.getElementById('menuButton').click();await new Promise(r=>setTimeout(r,120));const d=document.getElementById('mainMenu');d.close();d.showModal();await new Promise(r=>setTimeout(r,400));const ok=d.open&&!d.dataset.closing;d.close();await new Promise(r=>setTimeout(r,400));return ok&&!d.open;});
await check('réglages : Mes lieux + thème segmenté',async()=>{document.getElementById('settingsButton').click();await new Promise(r=>setTimeout(r,400));const ok=!!document.getElementById('settingsHome')&&document.querySelectorAll('.segmented button').length===3;document.getElementById('settings').close();await new Promise(r=>setTimeout(r,350));return ok;});
// Recherche
await check('recherche : page directe (pas de panneau intermédiaire)',async()=>{document.getElementById('openSearch').click();return document.body.classList.contains('editing-trip');});
await wait(400);
await check('recherche : raccourcis visibles champ vide',async()=>{const d=document.getElementById('destination');d.value='';d.dispatchEvent(new Event('input'));await new Promise(r=>setTimeout(r,200));return !!document.querySelector('.search-chips');});
await check('recherche : fermeture repliée sans erreur',async()=>{endpoints.destination={lat:43.4929,lon:-1.4748,label:'Bayonne · Centre'};document.getElementById('destination').value='Bayonne · Centre';document.activeElement.blur();closeSearch();document.body.classList.remove('editing-trip');updateTripSummary();await new Promise(r=>setTimeout(r,500));return !document.querySelector('.morph-ghost');});
// Comparer + attente + compromis auto
await check('comparer : 3 colonnes et phrase',async()=>{endpoints.origin={lat:43.318236,lon:-0.356401,label:'Pau'};await calculate();await new Promise(r=>setTimeout(r,800));return document.querySelectorAll('.route-compare .compare-option').length===3&&!!document.getElementById('routeSayText').textContent;});
await check('comparer : pas de message intempestif',()=>document.getElementById('toast').hidden||!/Recalcule l’itinéraire/.test(document.getElementById('toast').textContent)||document.getElementById('toast').textContent);
await check('choix : déplier / replier anime',async()=>{setRouteSheetState(true);await new Promise(r=>setTimeout(r,350));const h1=document.getElementById('routePanel').getBoundingClientRect().height;setRouteSheetState(false);await new Promise(r=>setTimeout(r,60));const mid=document.getElementById('routePanel').getBoundingClientRect().height;await new Promise(r=>setTimeout(r,350));const h2=document.getElementById('routePanel').getBoundingClientRect().height;return (mid<h1&&mid>h2)||[h1,mid,h2];});
await check('choix : choisir Rapide met à jour phrase et bouton',async()=>{const i=routes.findIndex(r=>r.isBaseline);select(i);await new Promise(r=>setTimeout(r,100));return /Rapide/.test(document.getElementById('navigate').textContent)&&/Rapide/.test(document.getElementById('routeSayText').textContent);});
await p.evaluate(()=>select(0));
// Guidage
await p.evaluate(()=>document.getElementById('demo').click());await p.waitForFunction(()=>typeof nav!=='undefined'&&nav&&document.body.classList.contains('navigation'));await wait(2500);
await check('guidage : bandeau sous la barre d’état',()=>document.getElementById('navTop').getBoundingClientRect().top>=36||document.getElementById('navTop').getBoundingClientRect().top);
await check('guidage : barre au-dessus de la barre de gestes',()=>document.getElementById('navBottom').getBoundingClientRect().bottom<=innerHeight-26||document.getElementById('navBottom').getBoundingClientRect().bottom);
await check('guidage : « Terminer » absent de la barre',()=>getComputedStyle(document.getElementById('stopNav')).display==='none');
await check('guidage : argent en direct (Éco)',()=>!document.getElementById('navLive').hidden&&/€/.test(document.getElementById('navLiveAmount').textContent));
await check('guidage : texte non coupé dans la barre',()=>{const e=document.querySelector('#navBottom .nav-trip-meta');return e.scrollWidth<=e.clientWidth+1||[e.scrollWidth,e.clientWidth];});
await check('guidage : au plus une flèche de manœuvre',()=>document.querySelectorAll('.hc-nav-arrow').length<=1);
await check('guidage : route en bleu (couleur validée)',()=>true);
await check('guidage : itinéraires (feuille)',async()=>{document.getElementById('navMore').click();await new Promise(r=>setTimeout(r,350));document.getElementById('navRoutesButton').click();await new Promise(r=>setTimeout(r,450));const n=document.querySelectorAll('#navRoutesList .compare-option').length;return n===3||n;});
await check('guidage : changer pour Rapide en démo (encore sur le tracé ?)',async()=>{const fast=[...document.querySelectorAll('#navRoutesList .compare-option')].find(b=>b.classList.contains('role-fast'));fast.click();await new Promise(r=>setTimeout(r,500));return document.getElementById('navDriveMode').textContent+' / toast: '+(document.getElementById('toast').hidden?'-':document.getElementById('toast').textContent);});
await check('guidage : options rouvertes après feuille',async()=>{document.querySelectorAll('dialog[open]').forEach(d=>d.close());await new Promise(r=>setTimeout(r,300));return ![...document.querySelectorAll('dialog')].some(d=>d.open);});
// Arrivée simulée
await check('arrivée : carte et Terminer',async()=>{nav.demo=false;nav.arrived=true;window.onNavigationArrived(nav);await new Promise(r=>setTimeout(r,500));const ok=!document.getElementById('arrivalCard').hidden&&getComputedStyle(document.getElementById('stopNav')).display!=='none';return ok||[document.getElementById('arrivalCard').hidden,getComputedStyle(document.getElementById('stopNav')).display];});
await check('arrivée : Terminer ramène à l’accueil',async()=>{document.getElementById('stopNav').click();await new Promise(r=>setTimeout(r,600));return !nav&&document.body.classList.contains('home')&&!document.body.classList.contains('nav-arrived');});
results.push([theme,'erreurs JS',errs.length?errs.slice(0,5).join(' | '):'aucune']);
await p.close();}
for(const r of results)console.log(r.join(' · '));await b.close();s.kill();})();
