# Refonte de l'interface — diagnostic, direction, plan

Écrit le 2026-11-17 (version 0.8.75). À lire avec [PLAN.md](PLAN.md) (étape F : défaire l'empilement de
l'interface) : la refonte visuelle et la refonte du code d'interface se font **ensemble**.

Demande de Théo : l'interface « fait générée par IA », brouillon. Il la veut professionnelle, propre,
lisible et contrastée comme Waze, avec un logo cohérent avec l'identité d'Hypercruise et une carte
adaptée à l'usage.

## 0. Méthode pour toute évolution de D.A. (décision de Théo, 2026-11-17)

Théo n'a pas aimé la D.A. appliquée directement dans l'app (e30a983). Désormais : (1) analyse du
problème visuel, (2) propositions dans le **laboratoire** `lab/` (`npm run lab`,
http://localhost:8800/lab/), (3) Théo teste dans son navigateur, (4) retour, (5) ajustement dans le labo,
(6) **validation explicite de Théo**, (7) alors seulement intégration dans l'app (copie des paramètres
JSON validés) et tests de non-régression. Plus de retouches de D.A. dans `app/assets/` sans l'étape 6.
Mode d'emploi : [lab/README.md](../lab/README.md). Premières propositions : variantes A (sobre
premium) et B (expressive Hypercruise), à comparer à « Actuel ».

## 0 bis. Retours de Théo sur A et B, recherche et essais C1–C4 (2026-11-17)

**Retours de Théo** : le bandeau de B est meilleur (« profond ») ; A a de meilleures couleurs mais perd la
hiérarchie des axes secondaires ; les bords noirs de B ne plaisent pas (bon contraste mais « vieillot »).
Référence voulue : **les couleurs du mode éditeur de Waze**, sur une D.A. ultra minimaliste et moderne
(« quasi 2027 »), dans l'esprit de la D.A. d'origine de l'app (avant e30a983) en plus pro.

**Couleurs mesurées** sur une capture de Waze en couleurs « éditeur » fournie par Théo (gardée en local,
`design/references/`, non versionnée) : fond `#F8F8F8`, bâtiments `#E0E4E5`, parcs `#C0F2CA`, autoroute
lavande `#C898F0` (bord à peine plus foncé `#A888D8`), axe majeur bleu ciel `#36C4F5`, axe mineur menthe
`#6EE191`, rue principale jaune `#F5E578`, rues **grises pleines** `#A8A8A8` sans bord, libellés `#585858`,
tiret blanc au centre des grands axes. Ce qui rend ce rendu moderne : aplats sans liseré sombre, fond
quasi blanc, hiérarchie par la couleur et la largeur, marquage blanc. Correspondance France retenue
(conventions de l'éditeur Waze) : autoroute → lavande, voie rapide et nationale (OSM trunk/primary) →
bleu, départementale principale (secondary) → menthe, autre départementale (tertiary) → jaune, rue → gris.

**Tendances 2026 relevées** (sources dans le compte rendu de session) : Apple (Liquid Glass, iOS 26–27) —
panneaux translucides flottants, profondeur, carte moins chargée ; Google Maps — feuilles du bas aux
grands arrondis qui laissent la carte visible ; Material 3 Expressive — couleur et formes plus
affirmées, lisibilité « d'un coup d'œil » ; Mapbox — contraste, hiérarchie, densité, lisibilité, 10–12
couleurs au plus. Retour de la profondeur après des années de « flat ».

**Essais dans le labo** (`lab/variants/c*.json`, jugés sur captures Pau, A64, ville, nuit, choix) :
- C1 (couleurs Waze de mémoire, liserés teintés) : trop terne, hiérarchie molle.
- C2 (couleurs mesurées, sans liseré, tirets) : bien plus proche de la référence ; tracé trop fin,
  rues grises trop lourdes en vue de ville.
- C3 : rues plus claires (`#C6C9CE`) et plus fines, dessertes discrètes : la ville respire.
- **C4** : tracé 18 px à bord blanc, qui domine les routes colorées. Base proposée pour la suite.
- Interface des C : D.A. d'origine (Jakarta, bleu `#0068ED`, menthe `#00D991`, encre `#142337`),
  bandeau bleu nuit **profond** (dégradé `#1B2B45` → `#0E1A2E`, liseré lumineux, ombre portée, flou).

Suite : choix objet par objet avec Théo dans le labo (couleurs des routes, rues, bords, tirets, bandeau,
police, tracé, nuit), puis seulement l'intégration.

## 0 ter. Choix objet par objet (Théo, 2026-11-17) → variante `hc-2027`

Chaque objet a été montré en 2 à 4 options dans le labo (`lab/variants/o1-…` à `o7-…`, captures
`design/captures/objet*`), puis tranché par Théo :

| Objet | Choix | Variante du labo |
|---|---|---|
| 1. Couleurs des routes | Logique éditeur Waze, teintes de la marque : autoroute `#A98BFF`, nationale `#3FA9FF`, départementale `#2EE6A0`, petite départementale `#FFD45C` | `o1-routes-marque` |
| 2. Rues et fond | Hybride « 4b » demandé par Théo : rues `#F7F8FA` à contour fin `#C9CFD7`, fond gris doux `#E8EBEF` | `o2-rues-4b` |
| 3. Marquage | Tirets blancs centraux gardés ; **péage = même couleur** que l'autoroute gratuite ; voie rapide **turquoise** `#19C3C3` | `o3-rapide-turquoise` |
| 4. Bandeau | Bleu nuit profond (dégradé, liseré lumineux, ombre) | `o4-bandeau-nuit` |
| 5. Tracé, véhicule | Tracé bleu à bord blanc et halo diffus ; véhicule en pastille blanche **en relief** (perspective selon l'inclinaison, tranche, ombre au sol, chevron couché) | `hc-2027-loc-3d` |
| 6. Interface, police | Verre clair (panneaux floutés, carte choisie liserée de menthe, boutons en pilule, grands arrondis) ; **Jakarta** | `o6-ui-verre` |
| 7. Nuit | Bleutée, couleurs atténuées | `o7-nuit-bleutee` |

Assemblage : **`lab/variants/hc-2027.json`**, affiché par défaut dans le labo face à « Actuel ».
**Mise à jour 0.8.77 (2026-11-18)** : variante `hc-2027-genereux-tirets` intégrée (vue large nette, routes généreuses en région, tirets en fondu de z13,5 à z14,2, trafic TomTom à la largeur de sa route).
**Validé par Théo et intégré (2026-11-17)** : `node tools/lab/to-app.cjs hc-2027` écrit
`app/assets/hc-params.js` (testé identique à la variante par `tests/map-params.cjs`) ; l'app en tire le
style de carte (`HCStyleFromParams`), le tracé (épaisseur, bord, halo), la position en relief
(`HCVehicleSvg`) et les variables `--hc-*` (`theme.css`, posées par `chrome.js` selon jour/nuit). Captures
avant/après : `design/captures/integration-*`. Pour une évolution : labo → validation → `to-app.cjs`. Prochaine
étape (méthode §0) : Théo valide `hc-2027` dans son navigateur (et si possible sur téléphone) ; alors
seulement, intégration dans l'app en copiant ces paramètres (carte via `HCStyleFromParams`, interface via
les variables `--hc-*`), avec tests et captures avant/après. Non vérifié à ce stade : Firefox, téléphone
réel, performance du halo et du flou sur téléphone.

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

- **Mascotte : l'originale** (`app/assets/mascot.png`, 1254 px, assez pour toutes les densités
  d'icône Android). Une version redessinée à la main en SVG a été essayée et **refusée par Théo** :
  « fait vectorielle, pas graphiste, moins belle ». Ne pas la refaire ainsi ; s'il faut un jour un
  vecteur, le faire vectoriser par un graphiste à partir de l'original. Usages : icône d'app, écran
  de lancement, bilan, arrivée, états vides ; jamais dans l'interface de conduite. Seule exception
  dessinée : la silhouette monochrome de l'éclair pour la notification Android (imposée par le système).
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
- Carte : **routes classées par couleur** (demande de Théo, inspirée du mode éditeur de Waze, pas
  copiée), `design/map-classes.js`, banc `design/map-bench.html`, captures `design/captures/` :
  autoroute à péage **ambre** (les tuiles portent `toll=1`), autoroute gratuite et voie rapide
  **violet**, nationale **rouge**, départementale **jaune**, petite départementale jaune pâle, rue
  **blanche** à liseré gris, desserte gris clair ; liserés de la même teinte en plus sombre, élargis de
  2,5 px (ceux du style actuel font moins de 1 px : rien ne se détache). Bleu électrique et menthe
  réservés au tracé et à l'économie. Version nuit (fond `#10161F`). Au soleil simulé, les routes
  classées restent visibles, celles du style actuel disparaissent presque. Reste : libellés de rue
  plus grands en guidage, stations-service, attribution réduite à « ⓘ ».
- Guidage : bandeau encre/menthe en haut ; en bas une ligne arrivée · durée · distance et le gain en
  menthe foncé ; panneau de limitation + vitesse actuelle sur fond encre ; deux boutons carte au plus.
- Choix d'itinéraire : même gabarit pour chaque rôle (puce de rôle, durée 28 px, gain 22 px, ligne
  « +temps · carburant », péage en ambre) ; carte choisie avec bordure encre et relief menthe.
- Textes : courts, sans jargon interne (« moteur », « corridor », « session », « démo · position
  simulée »). Tutoiement ou vouvoiement : à trancher par Théo.

### 2.6 Carte « routes classées » — conditions avant validation

Prototype : `design/map-classes.js` (recoloration seule, largeurs et ordre hérités du style de base) et
`design/map-bench.html`. Capture fiable obtenue (Chrome sans affichage, `design/captures/`) après
correction des largeurs de liseré (`widen()` : +2,5 px sur chaque palier de l'interpolation ; un
`['+', interpolate, n]` est refusé par MapLibre). Seuls le contraste jour/nuit et le soleil simulé sont
vus ; les points ci-dessous restent à mesurer, un par un. Pas de gros système de style avant ça.

1. **Largeurs** : une table classe × zoom dans une source lisible (le `hyper-map-style.js` actuel est
   un JSON d'une ligne). Grands axes dès z8, départementales z10–11, rues z13–14, service/chemins
   seulement de près et hors guidage ; facteur d'environ 1,3 en guidage incliné.
2. **Niveaux et croisements** : l'ordre réel tunnel → sol → pont (attributs `brunnel`/`layer`) passe
   **avant** le tri par importance ; une autoroute ne doit jamais paraître au-dessus d'un pont
   secondaire réel. À l'intérieur d'un niveau : liserés puis chaussées, triés par classe (séparer les
   couches regroupées ou `line-sort-key`). Vérifier sur captures zoomées de carrefours (Pau centre) et
   d'échangeurs.
3. **Péage** : l'attribut `toll` des tuiles est **purement indicatif** (présent sur les autoroutes,
   vérifié sur l'A64). Son absence ne veut jamais dire « gratuit » : pas de couleur « gratuit » déduite.
   Le coût reste calculé par `toll-data.js`. Couleur de classe forte en vue d'ensemble, désaturée en
   guidage (le tracé domine) ; péage signalé par un liseré ou un motif discret.
4. **3D et nuit** : inclinaison limitée vers 50–55°, horizon atténué, libellés réduits et plus grands
   en guidage, contraste nuit calibré sans éblouir. Banc à 0°, 45° et 60°, jour, nuit, soleil simulé.
   Ne pas compter sur la seule teinte (daltonisme rouge-vert) : la largeur porte aussi la hiérarchie.
5. **Performance**, avant/après, sur émulateur puis téléphone de Théo : temps jusqu'à `idle`, durée des
   images (médiane, p95), régularité des images (frame pacing), images perdues, blocages du fil
   principal (tâches longues), nombre de couches, poids du style. 16 ms n'est qu'une cible à 60 Hz,
   pas un critère universel : on juge la dégradation relative (au plus 10 % sur le p95) et l'absence
   de nouveaux blocages.
6. **Scénario de navigation active au banc** : tracé GPS rejoué, flèche de position, bandeau
   d'instruction, intersection complexe et changement de zoom en cours de trajet.

Limites connues : tuiles en ligne (OpenFreeMap), donc pas de carte sans réseau ni cache ; un style
complet à maintenir à chaque évolution des tuiles. Le moteur de routage n'est pas concerné.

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

- [x] Mascotte : l'originale, telle quelle (Théo) ; redessin vectoriel refusé.
- [x] Carte : routes colorées selon leur catégorie, péage à part (Théo, banc §2.5).
- [x] Bandeau de guidage : encre, menthe à l'approche (banc, §2.3).
- [x] Police : Barlow (banc, §2.4).
- [ ] Théo valide la planche `design/da.html` (couleurs, boutons, cartes, signature).
- [ ] Tutoiement ou vouvoiement ?
