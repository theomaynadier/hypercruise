# Choix d'itinéraire — maquette précise (labo, 2026-11-18)

Suite de la recherche validée. `npm run lab` → http://localhost:8800/lab/maquettes/choix/ · capture
`design/captures/choix-maquette-1.png`. Trajet de démonstration Pau → Valdurenque (fixtures du banc).

## Décisions

- **Trois routes côte à côte** (colonnes égales) au lieu d'une liste : rôle en couleur avec sa pastille
  (Éco vert, Compromis jaune, Rapide rouge), durée en gros, gain en pastille verte, péage en petit.
  Le Rapide est la référence (pas de gain).
- **Sur la carte, chaque tracé dans sa couleur** avec sa bulle (gain ou durée) ; le choisi est dessus,
  plus épais, bulle pleine. Tracé, bulle et colonne changent ensemble.
- **Le copilote résume le marché** en une phrase : « Je te conseille l'Éco : 23,60 € de moins pour 1 h 19
  de plus » ; si on prend le Rapide, il dit ce que ça coûte en plus. C'est l'incitation à l'Éco, sans
  bloquer le choix.
- **Trois chiffres du choix** (carburant, péages, distance et litres) puis **un seul bouton** violet
  « Démarrer en … ». Détails et options en liens discrets.
- **Calcul en cours** : barre de progression, routes affichées dès qu'elles sont prêtes, la manquante en
  gris « je cherche… » ; on peut partir sans attendre (déjà possible dans l'app).
- Barre du haut : retour, « Ma position → destination », modifier.

## Limites

- Le choix du Compromis (plusieurs compromis possibles dans l'app) n'est pas encore dessiné : une touche
  sur la colonne pourra ouvrir la liste des compromis sous les colonnes.
- Un 4ᵉ itinéraire (Variante) : colonne supplémentaire neutre ou défilement horizontal, à dessiner si
  besoin.

## Itération 2 (Théo : « l'intention est bonne mais un peu brouillon »)

Épurée : la feuille ne garde que quatre éléments — la phrase du copilote, trois colonnes à trois lignes
(rôle en couleur, durée, gain ou « référence »), une ligne de détail du choix avec « Détails », le bouton.
Retiré : pastilles d'icône et coche des colonnes, péage dans les colonnes, rangée de trois chiffres, lien
Options (déjà dans la barre du haut via « modifier »). Bulles de carte plus petites, seule la choisie est
pleine. Capture `design/captures/choix-maquette-2.png`.

## Retour de Théo sur l'itération 2

« C'est déjà mieux, même si c'est perfectible. » Ajouté : départ (rond violet) et arrivée (point violet
cerclé) sur la carte. À perfectionner à l'intégration, sur l'app réelle : cadrage de la carte (tracés
plus grands), position des bulles près du départ, longueur de la phrase du copilote (une ligne si
possible), choix parmi plusieurs compromis, 4ᵉ itinéraire.
