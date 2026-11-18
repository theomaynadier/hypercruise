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
- Pas encore décliné : recherche, réglages, menu, options de guidage — mêmes composants à appliquer.
- Le tracé de guidage passe en turquoise (Éco) ; pour un trajet Rapide il prendrait le bleu.
