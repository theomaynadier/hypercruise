# Direction unifiée — décisions (labo, 2026-11-18)

Synthèse de G1 (lisibilité), G2 (couleur, personnalité) et G3 (nuit, contraste), demandée par Théo.
Un seul jeu de composants, deux ambiances (jour, nuit) qui ne changent que les jetons. Maquette :
`npm run lab` → http://localhost:8800/lab/maquettes/hc-2027/ · capture `design/captures/hc-2027-unifiee.png`.

## Grammaire des couleurs (la règle qui fait l'identité)

| Rôle | Jour | Nuit | Sert à |
|---|---|---|---|
| Violet = marque et action | `#6D28D9` | `#8B5CF6` | logo, bouton principal, bloc héros, sélection |
| Turquoise = Éco **et** l'argent gagné | `#0F766E` | `#2DD4BF` | itinéraire Éco, tous les montants économisés |
| Ambre = Compromis | `#B45309` | `#FBBF24` | itinéraire Compromis, série 🔥 |
| Bleu = Rapide | `#2563EB` | `#60A5FA` | itinéraire Rapide (référence) |

Contrastes mesurés (WCAG) : montants jour 5,5:1 sur blanc, nuit 9,5:1 ; bouton violet 7,1:1 ;
bandeau 17,6:1 ; textes secondaires ≥ 6,5:1. Ambre et turquoise de jour foncés d'un cran par rapport à G1/G2
(3,2 et 3,7:1 → 5,0 et 5,5:1) pour tenir au soleil.

## Retenu

- **G1** : structure et hiérarchie (listes à filets, une seule feuille du bas, chiffres en héros), surfaces
  blanches nettes.
- **G2** : le **bloc héros violet plein** pour les économies (accueil, bilan) — c'est lui qui donne le
  caractère ; les couleurs de rôle partout (points, tracés, bulles, barre de répartition).
- **G3** : la nuit complète, pas une inversion : fond violet très sombre, accents turquoise légèrement
  lumineux (flèche de manœuvre, montants), bandeau violet profond.
- **F** : panneaux flottants avec profondeur (barre de recherche, feuille du bas, bas de guidage).

## Écarté, et pourquoi

- **Dégradés sur les chiffres** (G2) : beaux en capture, illisibles au soleil et variables selon le fond.
  Les montants sont toujours en turquoise plein.
- **Tuiles pleines multicolores du bilan** (G2) : quatre aplats vifs se disputaient l'attention avec le
  héros. Remplacées par des tuiles neutres à **icône teintée** de la couleur du sujet.
- **Une couleur différente par montant** : l'argent gagné a une seule couleur (turquoise), quel que soit
  l'itinéraire ; l'ambre et le bleu désignent des itinéraires, pas de l'argent. Lecture instantanée.
- **Mode sombre par défaut** (G3) : la nuit reste l'ambiance nocturne ; de jour, le sombre fatigue moins
  mais se lit moins bien au soleil.
- **Barre d'onglets permanente** (F) : prend de la place à la carte et duplique le menu ; l'accès au bilan
  passe par l'anneau d'objectif de la barre de recherche.

## Amélioré / nouveau

- **Bulles d'itinéraire sur la carte** : chaque itinéraire porte son étiquette (gain ou durée) dans sa
  couleur, posée là où il s'écarte des autres et sans chevauchement ; la choisie est pleine. On compare
  sur la carte sans lire la liste.
- **Anneau d'objectif** dans la barre de recherche : progression du mois visible en permanence, ouvre
  le bilan.
- **Raccourcis chiffrés** : « Maison · 18 min · Éco −1,10 € » — l'intérêt de l'Éco dès l'accueil.
- **Bas de guidage en 3 colonnes** (arrivée, reste, économie en direct), l'économie surlignée.
- **Bilan** : répartition Éco / Compromis / Rapide de tes trajets (barre colorée) et derniers trajets
  avec le gain de chacun.
- Couleurs routières de la carte atténuées (mêlées au fond) pour que les trois itinéraires restent
  distincts des routes violettes, bleues et turquoise de la carte.

## Limites

- Maquette statique (HTML) ; chiffres de démonstration. Rien n'est intégré dans l'app.
- **Économie en direct** et **gain sur les raccourcis Maison / Travail** : demandent du calcul nouveau dans
  l'app (estimation au fil du trajet, plan pré-calculé). Fonctionnalités à part, pas seulement de la D.A.
- Couleurs routières atténuées : à revalider sur téléphone (la carte « généreux » perd un peu d'éclat).
- Le tracé de guidage passe en turquoise (Éco) ; pour un trajet Rapide il prendrait le bleu.

## Écrans secondaires (`ecrans.html`, capture `design/captures/hc-2027-ecrans-secondaires.png`)

Recherche, menu, réglages, options de guidage, feuille de route, en jour et en nuit, avec le contenu réel
de l'app 0.8.77.

- **Listes groupées** (un bloc arrondi, filets fins) partout à la place des cartes empilées une par ligne.
  Pastilles d'icône aux couleurs de rôle : violet = action, turquoise = destinations, ambre = péages,
  bleu = paramètres, gris = technique.
- **Interrupteurs violets** (action) à la place des cases à cocher du navigateur ; jamais turquoise, réservé
  à l'argent et à l'Éco. Thème : sélecteur segmenté Auto / Jour / Nuit au lieu d'une liste déroulante.
- **Recherche** : panneau qui descend du haut (champs départ / arrivée groupés), filtres en puces (Éco,
  Sans péage, Gros axes), récents avec leur gain Éco, bouton Comparer violet.
- **Menu** : feuille du bas avec l'identité (logo, véhicule), le bloc héros du bilan cliquable, puis deux
  groupes (usage, technique).
- **Options de guidage** : trois actions rapides en tuiles (voix, recalculer, radars, actives en violet),
  puis la liste ; « Terminer le trajet » isolé en rouge doux, pour éviter un appui involontaire.
- **Feuille de route** : résumé arrivée / reste / économie, étape en cours surlignée en turquoise, distance
  à droite.
- **Écarté** : les longs paragraphes explicatifs des menus actuels (compteur, voix, trafic, radars). Ils
  vont dans une aide ou en sous-titre d'une ligne ; à rédiger lors de l'intégration.

## Intégration proposée

Rien de tout cela n'est encore dans l'app. L'intégration demande deux choses de nature différente :

1. **D.A. pure** (feuilles de style, structure HTML des écrans, icônes) : refonte de l'interface existante,
   sans changer le calcul. Gros chantier (environ 15 écrans et dialogues, `chrome.js` qui réécrit `app.js`),
   à mener écran par écran avec captures avant/après et `npm run test:ui` à chaque étape.
2. **Fonctions nouvelles** montrées dans les maquettes : économie en direct pendant le guidage, gains sur
   Maison / Travail, série 🔥, répartition des choix dans le bilan. Elles demandent du calcul et des
   données nouvelles ; à décider séparément.

## Itération 2 (retour de Théo : icônes bizarres, Éco pas juste, un poil de modernité)

- **Icônes** : les « icônes » étaient des caractères Unicode (⌂ ▣ ⚙ ↺ ⟲ ↰) et des émojis (🔥 ⛽ 📡 🔊), de
  style et d'épaisseur différents selon le téléphone. Remplacées par un jeu unique dessiné pour Hypercruise
  (`icons.js`, trait 2 px, bouts ronds, grille 24) : accueil, bilan, menu, réglages, options de guidage,
  feuille de route (flèches de manœuvre comprises).
- **Turquoise Éco** : séparé en deux jetons. `--eco` vif `#14B8A6` pour les aplats (tracé, points, flèche
  de manœuvre, puces, bulle choisie) ; `--eco-ink` `#0F766E` pour le texte et les montants (5,5:1 sur
  blanc). Le turquoise foncé seul rendait l'Éco terne. Sur les aplats vifs, texte et pictogrammes en encre
  foncée `#042F2E` (lisible), plus en blanc.
- **Réglages** : grand titre, carte véhicule violette en tête (consommation et prix en un coup d'œil),
  une icône par préférence.
- **Logo** : même éclair, pastille violette avec reflet supérieur et liseré lumineux (plus « objet », moins
  plat). La mascotte est inchangée.

## Itération 3 (retour de Théo : « les logos sont bizarres, pas super modernes »)

- **Icônes : Phosphor Icons** (MIT, `PHOSPHOR-LICENSE.txt`) au lieu d'un jeu dessiné à la main. Raison :
  un jeu professionnel est plus fin, homogène et complet (plus de 1 200 icônes, même grille, même optique) ;
  dessiner une iconographie de qualité est un métier, et le refaire nous-mêmes n'apporterait rien.
- Graisses : **duotone** pour les pastilles de listes et les tuiles (aplat léger + trait, adapté à une D.A.
  colorée) ; **bold** pour les flèches de manœuvre et les chevrons (lecture rapide) ; **fill** pour la
  flamme de la série. Embarquées en local (42 Ko, hors ligne) par `tools/icons/build-phosphor.cjs`, qui
  servira aussi à l'intégration dans l'app.

## Itération 4 (retour de Théo : pas d'icônes sur le guidage ni sur le choix Éco / Compromis / Rapide)

- **Choix** : une pastille d'icône par rôle (Éco = feuille, Compromis = balance, Rapide = éclair), pleine en
  turquoise pour l'itinéraire choisi ; détails en mini-pictogrammes (durée, temps en plus, péage,
  carburant) au lieu d'une ligne de texte ; bouton Démarrer avec icône.
- **Guidage** : colonne de boutons sur la carte (options en violet plein, son, recentrer, couches) ;
  libellé « Économie » avec tirelire. Arrivée et Reste restent sans icône : la barre devenait trop serrée
  pour un gain nul en lecture.

## Itération 5 (retour de Théo : « pas assez moderne minimaliste ») — `minimal.css`

Règle : **la couleur ne sert qu'aux 4 rôles et aux montants**, tout le reste est neutre.
- Icônes Phosphor en graisse **regular** (trait fin), monochromes, sans pastille colorée ; seules les
  icônes de rôle du choix gardent leur couleur.
- Surfaces pleines (plus de flou), ombres très douces, filets de 1 px au lieu de cartes ombrées ; blocs
  violets à plat (sans dégradé ni ombre).
- Libellés de section en minuscules grises au lieu de capitales violettes.
- Choix : itinéraires en liste à filets, détails en une ligne de texte ; sélection = simple teinte.
- Guidage : 2 boutons sur la carte au lieu de 4 (options, recentrer ; le son passe dans les options) ;
  économie sans encadré.
- Options de guidage : actions rapides en contour, l'active teintée ; « Terminer » en contour rouge.
- Bulles d'itinéraire plus petites.
