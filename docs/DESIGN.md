# Refonte de l'interface — diagnostic, direction, plan

Écrit le 2026-11-17 (version 0.8.75). À lire avec [PLAN.md](PLAN.md) (étape F : défaire l'empilement de
l'interface) : la refonte visuelle et la refonte du code d'interface se font **ensemble**.

Demande de Théo : l'interface « fait générée par IA », brouillon. Il la veut professionnelle, propre,
lisible et contrastée comme Waze, avec un logo cohérent avec l'identité d'Hypercruise et une carte
adaptée à l'usage.

## 1. Pourquoi ça « fait IA » — mesuré, pas ressenti

| Symptôme | Mesure (CSS de la 0.8.75) | Effet |
|---|---|---|
| Aucun système | **371 couleurs** distinctes, **27 rayons** d'arrondi, **34 tailles** de texte, **10 graisses** (dont 650, 750, 850) | Chaque écran a été retouché à part : rien ne s'aligne |
| Deux feuilles qui se battent | `style.css` (2 091 lignes) + `design.css` (3 093) ; 179 sélecteurs sur 301 redéfinis | Un changement à un endroit en casse un autre |
| La « recette IA » | Plus Jakarta Sans en graisse 800 partout, titres géants (« On va où ? »), cartes blanches flottantes très arrondies avec ombre douce, aplats menthe pastel | C'est le rendu par défaut des maquettes générées |
| Mascotte autocollant | Éclair à visage souriant, traits d'étincelle, relief décalé (`mascot.png`), utilisé comme logo, icône Android et bouton « Mon bilan » | Lu comme une image générée, pas comme une marque |
| Icônes hétérogènes | Pleines, en deux tons, avec accent menthe (`icons.js`) | Ton enfantin, pas d'outil |
| Textes bavards ou techniques | « Nouveau moteur prêt… corridors économes », « DÉMO · POSITION SIMULÉE », « hypercruise ● », « estimation provisoire · moteur local » | Le jargon interne arrive à l'écran |
| Carte délavée | Fond `#f8faf8`, routes gris clair, parcs vert pastel ; en guidage la carte paraît vide autour du tracé | Illisible en plein soleil ; aucune hiérarchie des routes |
| Encombrement de la carte | 3 gros boutons ronds empilés, bloc d'attribution sur deux lignes qui chevauche les boutons et le nom de rue, bulles radar qui se chevauchent | Rien ne domine : l'œil ne sait pas où aller |

Ce n'est pas un problème de goût : c'est l'absence de **règles**. Une équipe de cent personnes ne
dessine pas mieux écran par écran ; elle s'impose un système (jetons de couleur, échelle de texte,
grille, composants) et refuse tout ce qui en sort.

## 2. Direction retenue après essais (2026-11-17, seconde passe)

Théo aime la mascotte : elle reste la marque. Le problème n'est pas elle, c'est l'interface autour
qui l'imite en pastel. Principe : **une interface sobre et précise, pour que la mascotte ressorte**
(comme les apps à personnage fort et interface nette). Planche complète : `design/da.html` ; banc
d'essai : `design/bench.html` (servir la racine du dépôt : `python3 -m http.server 8790`).

### 2.1 La D.A. vient de la mascotte

Couleurs mesurées sur `mascot.png` : bleu électrique `#0850F8`, menthe `#08E090`, encre `#080808`,
reflet blanc. Formes : éclair penché à angles arrondis, **relief décalé net** (sans flou), traits
noirs épais à bouts ronds. Tout le reste en découle :

- **Mascotte vectorielle** `design/mascot.svg` : mêmes formes, bords nets à toutes les tailles (le PNG
  a des bords crénelés). Usages : icône d'app, écran de lancement, bilan, arrivée, états vides.
  Jamais dans l'interface de conduite. Variantes : éclair blanc + relief menthe sur bleu ; éclair
  seul monochrome pour la notification Android. Aux petites tailles (< 48 px), retirer les traits
  d'étincelle.
- **Mot-symbole** : HYPERCRUISE en Barlow 700 italique (l'italique reprend l'inclinaison de l'éclair).
- **Signature** : le relief décalé net de la mascotte, réservé au bouton principal (relief bleu foncé
  sous le bouton) et à la carte d'itinéraire choisie (ombre menthe décalée). Nulle part ailleurs.
- **Icônes** : au trait, 2,2 px, bouts ronds, couleur du texte : les traits de la mascotte.

### 2.2 Couleurs (9 jetons + 2 teintes de puce)

Bleu `#0850F8` (action, tracé) · bleu foncé `#0636B0` (relief, texte sur bleu pâle) · menthe
`#08E090` (fond d'économie, jamais en texte sur blanc : 1,7:1) · menthe foncé `#007A4D` (gains en
texte) · encre `#0B0F17` · encre 2 `#4A5568` · ligne `#D5DBE3` · sol `#F2F4F7` · blanc · péage
`#B45309` · danger `#D92D20`. Plus d'aplats pastel en fond de carte ou de bouton.

### 2.3 Bandeau de guidage : encre — mesuré

Banc `design/bench.html`, même police, sur la vraie carte, trois conditions (normal ; soleil simulé
par contraste 0,42 / luminosité 1,3 ; coup d'œil simulé par flou 1,6 px) :

| Bandeau | Texte | Ligne secondaire | Bandeau / carte | Au soleil |
|---|---|---|---|---|
| **Encre** | 19,2:1 | 9,3:1 | 18,3:1 | reste lisible, se détache |
| Bleu électrique | 6,0:1 | 4,6:1 | 5,7:1 | devient bleu pâle, texte faible ; se confond avec le tracé bleu |
| Clair | 19,2:1 | 7,5:1 | **1,0:1** | se fond dans la carte |

Retenu : **encre**, qui passe en **menthe** (texte encre, 10,8:1) quand la manœuvre est proche.
Constat commun : au flou, aucun texte de 13–14 px ne se lit, quelle que soit la police → **rien
sous 16 px pendant la conduite** ; la ligne « puis à droite » passe à 16 px.
Constat carte : au soleil, les rues grises disparaissent, seul le tracé reste → le style de carte
doit être recontrasté (§2.5).

### 2.4 Police : Barlow — mesurée

Cinq polices au banc, mêmes tailles, gras 700 :

| Police | Hauteur d'x | Largeur de « 15:05 · 4 h 34 · 270 km » à 24 px | Chiffres « 0123456789 1/7 3/8 » sur 300 px |
|---|---|---|---|
| Plus Jakarta (actuelle) | 72 % | 254 px | une ligne, juste |
| Overpass | 73 % | 240 px | passe à la ligne |
| Inter | 74 % | 264 px | passe à la ligne |
| Roboto | 75 % | 248 px | une ligne |
| **Barlow** | 74 % | **229 px** (−10 %) | une ligne |

Retenue : **Barlow** (libre, OFL), inspirée de la signalisation routière californienne : la plus
compacte (utile sur téléphone étroit), lettres hautes, caractère « tableau de bord ». Au flou, ses
petits textes sont un peu moins nets que Roboto : d'où le minimum de 16 px. Graisses 400 et 700
(600 pour les puces). Échelle : 14 (hors conduite) · 16 · 18 · 20 · 28 · 44. Fichiers TTF à
embarquer dans l'APK (hors ligne).

### 2.5 Forme, carte, écrans

- Rayons : 6 (puces), 12 (cartes, boutons), 20 (panneau du bas), cercle (boutons carte, bordure
  encre 2 px). Grille de 8 px, marges de 16 px, cibles ≥ 48 px.
- Carte : style jour/nuit recontrasté (routes hiérarchisées et plus sombres, péages marqués,
  stations-service visibles, moins de points d'intérêt, attribution réduite à « ⓘ »), tracé bleu à
  liseré bleu foncé, alternatives grises. À valider au banc soleil.
- Guidage : bandeau encre/menthe en haut ; en bas une ligne arrivée · durée · distance et le gain en
  menthe foncé ; panneau de limitation + vitesse actuelle sur fond encre ; deux boutons carte au plus.
- Choix d'itinéraire : même gabarit pour chaque rôle (puce de rôle, durée 28 px, gain 22 px, ligne
  « +temps · carburant », péage en ambre) ; carte choisie avec bordure encre et relief menthe.
- Textes : courts, sans jargon interne (« moteur », « corridor », « session », « démo · position
  simulée »). Tutoiement ou vouvoiement : à trancher par Théo.

## 3. Comment le faire sans tout casser

L'interface actuelle est un empilement : `chrome.js` réécrit 7 fonctions d'`app.js`, deux feuilles de
style se contredisent. Repeindre par-dessus ajouterait une troisième couche. Ordre proposé :

1. **Valider la direction avec Théo** sur maquettes statiques : logo (2–3 pistes), police, bandeau de
   guidage, carte de choix. Rien n'est codé avant son accord.
2. **Instrument d'abord** : captures de référence de chaque écran (accueil, recherche, choix, guidage
   jour/nuit, réglages, bilan) avec Playwright sur l'aperçu, en 375 × 812. Elles servent à comparer
   avant/après et à voir les régressions.
3. **Jetons** : un fichier `tokens.css` (couleurs, tailles, rayons, ombres), et une règle de test qui
   refuse toute couleur ou taille en dur hors de ce fichier.
4. **Écran de guidage** en premier (le plus important pour la sécurité et l'image), en le sortant de
   `chrome.js` vers un module de vue propre.
5. **Style de carte** jour et nuit (`hyper-map-style.js`, aujourd'hui une seule ligne de JSON : le
   remettre en source lisible et générée).
6. **Choix d'itinéraire**, puis **accueil et recherche**, puis **réglages et bilan**.
7. **Logo et icône Android** (icône adaptative, notification monochrome, écran de lancement).
8. Supprimer `style.css`/`design.css` une fois tous les écrans migrés.

Chaque étape : captures avant/après, `npm test` et `node tests/run.cjs --ui`, et une capture sur
émulateur. Critères mesurables :

- contraste texte ≥ 4,5:1 partout, ≥ 7:1 dans le bandeau de guidage ;
- distance de la prochaine manœuvre lisible à 1 m (≥ 40 px CSS) ;
- au plus 3 éléments flottants sur la carte en guidage ;
- au plus 14 couleurs, 6 tailles de texte, 2 graisses, 4 rayons dans le CSS final.

## 4. Décisions

- [x] Mascotte : gardée comme marque (Théo), redessinée en vecteurs (`design/mascot.svg`).
- [x] Bandeau de guidage : encre, menthe à l'approche (banc, §2.3).
- [x] Police : Barlow (banc, §2.4).
- [ ] Théo valide la planche `design/da.html` (couleurs, boutons, cartes, signature).
- [ ] Tutoiement ou vouvoiement ?
