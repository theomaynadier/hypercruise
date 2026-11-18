# Accueil — maquette précise (labo, 2026-11-18)

Demande de Théo : l'accueil « Où va-t-on ? + Maison / Travail » est trop monochrome, impersonnel et daté.
Maquette : `npm run lab` → http://localhost:8800/lab/maquettes/accueil/ · capture
`design/captures/accueil-maquette-1.png`.

## Ce qui change, et pourquoi

- **Le copilote** : la mascotte devient l'avatar en haut à gauche (ouvre le menu). L'app a un visage.
- **La salutation parle de toi** : « Bonsoir · Ta 306 a déjà économisé 17,00 € en novembre », le montant
  en vert dans la phrase, l'anneau d'objectif à droite. Personnel sans demander de prénom.
- **Une palette de lieux** distincte des rôles : corail (Maison), ciel (Travail), rose, sarcelle, corail
  pour les récents. Chaque lieu se reconnaît à sa couleur, sans lire. Pastilles pleines à icône blanche
  (Phosphor « fill »), cartes teintées.
- **Récents avec le gain du trajet** (donnée existante des trajets terminés) ; « à confirmer » si inconnu.
- **Recherche** : un bouton violet plein à gauche (l'action), « choisir sur la carte » à droite.
- **Déplié** : le mois en bloc violet avec barres par semaine.
- **Premier lancement** : lieux en pointillés « Ajouter », le copilote explique l'app en une phrase.

## Limites / à décider

- Durées vers Maison / Travail (« 12 min ») : calcul nouveau au lancement (fonction, pas D.A.).
- Barres par semaine : à partir des trajets terminés, faisable sans calcul de route.
- Le vert Éco et les routes vertes du fond de carte restent proches (carte 0.8.77, non touchée).
