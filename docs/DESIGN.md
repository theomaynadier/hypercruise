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

## 2. Direction proposée

Principe : **un outil de conduite, pas une app de bien-être.** Lisible à un coup d'œil, à 1 m, en plein
soleil, la main sur le volant. L'identité vient de la précision et de la couleur d'économie, pas des
décorations.

### 2.1 Marque

- **Garder** l'éclair bleu + vert : c'est l'identité existante (énergie, économie).
- **Redessiner** en marque géométrique : éclair plat, angles nets et constants, sans visage, sans
  étincelles, sans reflet. Le vert devient une **trace** (la route économe) qui traverse ou borde
  l'éclair, pas un relief 3D. Une version monochrome pour la notification Android, une version icône
  adaptative (fond plein, marque centrée dans la zone sûre de 66 dp).
- La mascotte à visage peut survivre **hors de la conduite** (badges du bilan, état vide), jamais dans
  la barre du haut ni comme icône.
- Mot-symbole : « Hypercruise » en capitales légèrement espacées, une seule graisse.

### 2.2 Typographie

- **Overpass** (libre, OFL) : dessinée d'après Highway Gothic, la police des panneaux routiers
  américains. Cohérente avec le sujet, très lisible en chiffres, et elle n'a pas le « look IA ».
  Chiffres tabulaires pour distances, heures, prix.
- Embarquée dans l'APK (le guidage marche hors ligne), deux graisses : 400 et 700. Pas de 800.
- Échelle fixe, 6 tailles : 12 · 14 · 16 · 20 · 28 · 44 (la dernière réservée à la distance de la
  prochaine manœuvre et à la vitesse).

### 2.3 Couleurs (jetons, ≈ 14 au total)

- Neutres : encre `#0E1726`, texte secondaire `#4A5568` (contraste ≥ 7:1 sur blanc), ligne `#D9DEE5`,
  fond `#FFFFFF`, fond secondaire `#F2F4F7`.
- Action : bleu `#0057D9` (boutons, tracé choisi). Économie : vert `#00A86B` (gains, carte Éco).
  Péage/attention : ambre `#B76E00`. Danger/limite dépassée : rouge `#D92D20`.
- Bandeau de guidage : **fond encre `#0E1726`, texte blanc** (contraste maximal, comme Waze et
  Google Maps), qui passe au vert quand la manœuvre est imminente.
- Nuit : vraie palette sombre (fond `#0B111A`), pas une inversion.
- Plus d'aplats pastel : les surfaces sont blanches avec une ligne de 1 px ; l'ombre est réservée à ce
  qui flotte au-dessus de la carte.

### 2.4 Forme et mise en page

- 4 rayons seulement : 6 (puces), 12 (cartes, boutons), 20 (panneau du bas), cercle (boutons carte).
- Grille de 8 px, marges latérales de 16 px, cibles tactiles ≥ 48 px.
- Icônes : un seul jeu au trait, 2 px, coins arrondis, une couleur (celle du texte).
- Textes : vouvoiement ou tutoiement **choisi une fois** (à trancher avec Théo), phrases courtes,
  aucun terme interne (« moteur », « corridor », « session », « démo · position simulée »).

### 2.5 Carte adaptée à la conduite

- **Style propre à Hypercruise**, jour et nuit, construit sur les tuiles actuelles :
  - routes plus contrastées et hiérarchisées (autoroute, nationale, départementale, rue) ;
  - autoroutes à péage marquées discrètement (c'est le cœur du produit) ;
  - tracé choisi épais avec liseré sombre ; alternatives grises, minces, sans liseré ;
  - libellés plus grands en guidage, moins de points d'intérêt ; bâtiments et végétation estompés ;
  - stations-service visibles (c'est une app d'économie de carburant).
- En guidage : vue inclinée, zoom selon la vitesse (`nav-camera.js` le fait déjà), carte orientée
  dans le sens de la marche, nom de la rue actuelle en pastille sous la flèche.
- Attribution réduite à un « ⓘ » qui ouvre les mentions (conforme aux licences OSM/OpenMapTiles).
- Bulles radar et péage : petites pastilles qui évitent les autres pastilles, les marqueurs et les
  panneaux (AUDIT §3 n° 16).

### 2.6 Écrans

- **Guidage** (priorité 1) : bandeau sombre en haut (flèche 64 px, distance 44 px, rue 20 px, et la
  manœuvre suivante en petit) ; en bas, une seule ligne : arrivée · durée · distance, et le gain estimé
  en vert ; panneau de vitesse rond (convention de Vienne) avec la vitesse actuelle à côté ; deux
  boutons sur la carte au plus (recentrer, son).
- **Choix d'itinéraire** : liste de cartes alignées, même gabarit pour chaque rôle (Rapide, Éco,
  Compromis, Extremiling) : durée en gros, écart de temps et gain en euros en second, une ligne
  « carburant · péage » ; le rôle par une couleur et un libellé, pas par des badges différents.
- **Accueil** : champ de recherche en haut (comme toute app de navigation), raccourcis Maison/Travail
  en une ligne compacte, récents en liste ; le bilan devient un chiffre discret, pas un bouton-mascotte.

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

## 4. Décisions à prendre par Théo

- [ ] Garder l'éclair bleu/vert comme base du logo (recommandé) ou repartir d'une autre idée ?
- [ ] Mascotte : supprimée, ou gardée seulement dans le bilan ?
- [ ] Police : Overpass (recommandé, esprit panneau routier) ou une police système neutre ?
- [ ] Tutoiement ou vouvoiement ?
- [ ] Bandeau de guidage sombre en permanence (recommandé) ou clair le jour ?
