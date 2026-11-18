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

## Itération 2 (Théo : variante « ChatGPT » rejetée, « on améliore celle-ci »)

- **Tes lieux sur la carte** : Maison et Travail épinglés dans leur couleur ; on relie la carte et la
  feuille d'un regard. Absents tant qu'ils ne sont pas enregistrés.
- **Recentrer** descend au-dessus de la feuille (sous le pouce) ; le haut ne garde que le copilote.
- **Recherche en vedette** : plus haute (62 px), texte foncé en gras, liseré violet et ombre colorée.
- **Économie en pastille verte** dans la phrase ; gains des récents en pastilles vertes.
- **Cartes de lieux** : dégradé de la couleur du lieu, durée avec une voiture, pastille d'icône 44 px.
- **Feuille** : liseré lumineux en haut ; de nuit, léger dégradé violet.
- Capture : `design/captures/accueil-maquette-2.png`.

## Validation (Théo, 2026-11-18)

Accueil validé, à condition qu'un glissement vers le bas réduise la feuille : les cartes disparaissent,
la carte prend ≈ 75 % de l'écran. Ajouté : état **réduit** (feuille 168 px sur 760 → carte ≈ 78 %) avec
la recherche et une ligne d'économie ; glisser vers le haut ou toucher la ligne rouvre. Trois hauteurs :
réduit, au repos, déplié. Capture `design/captures/accueil-maquette-3.png`.
