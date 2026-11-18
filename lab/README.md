# Laboratoire de maquettes

Atelier isolé de l'app pour essayer une direction visuelle **avant** de toucher au code de production.

```bash
npm run lab          # puis ouvrir http://localhost:8800/lab/ dans Firefox ou Chrome
```

Le serveur (`lab/server.cjs`) n'écoute que sur 127.0.0.1, sert le dépôt en lecture seule (jamais
`signing/`) et enregistre les variantes dans `lab/variants/`. Les tuiles viennent d'OpenFreeMap, comme
dans l'app : il faut du réseau.

## Méthode (règle du projet, voir docs/DESIGN.md §0)

1. Analyse du problème visuel.
2. Une ou plusieurs propositions dans le labo (une variante = un fichier `lab/variants/<id>.json`).
3. Théo teste dans son navigateur.
4. Retour de Théo.
5. Ajustement dans le labo.
6. **Validation explicite de Théo.**
7. Seulement alors : intégration dans l'app (copier les paramètres validés) et tests de non-régression.

Aucune retouche de D.A. directement dans `app/assets/` sans l'étape 6.

## Ce que montre le labo

- Deux cadres de téléphone (Samsung S24 Ultra 412 × 915, petit 360 × 740, moyen 390 × 844), côte à
  côte ou en avant/après (« Voir l'autre »). À l'arrêt, glisser une carte déplace l'autre à l'identique.
- La vraie carte MapLibre de l'app, avec le style produit par les paramètres de la variante.
- Une navigation simulée sur `tests/fixtures/cycle13/hc-fast.json` (Pau → Valdurenque, trajet Rapide) :
  temps de parcours, limitations (`maxspeed`) et consignes de BRouter enregistrés dans la fixture, nom
  de rue lu sur la carte. La caméra (inclinaison, zoom selon la vitesse) est celle de la variante de
  **gauche**, pour comparer dans les mêmes conditions. Ni moteur de routage ni GPS.
- Écrans : guidage, choix d'itinéraire (chiffres du banc 0.8.75, Pau → Valdurenque), accueil, menu.
- Ambiances : jour, nuit, plein soleil simulé (contraste 0,42, luminosité 1,3).
- Panneau de réglages à effet immédiat sur la variante choisie (« Régler gauche / droite ») : couleurs
  de la carte et de l'interface (jour ou nuit selon l'ambiance affichée), largeur des routes par
  classe, liseré, taille des libellés, points d'intérêt, bâtiments, tracé, caméra, police, taille du
  texte, arrondis, flou du bandeau, relief, ombre.
- « Enregistrer » écrit `lab/variants/<id>.json` et garde l'ancienne version dans
  `lab/variants/.history/` ; « Versions précédentes » la recharge ; « Enregistrer sous… » crée une
  nouvelle variante.

## Une seule source de vérité

`app/assets/map-classes.js` transforme un jeu de paramètres en style MapLibre (`HCStyleFromParams`) et
en variables CSS (`HCTokensFromParams`). Le labo et l'app appellent les mêmes fonctions : intégrer une
variante validée revient à copier son JSON dans l'app, pas à réécrire du code. `tests/map-params.cjs`
vérifie que le style actuel de l'app ne bouge pas et que chaque variante est valide.

Limites : les composants d'interface du labo (`lab/lab.css`) sont des maquettes fidèles en mise en page,
pas le code de l'app ; les chiffres du choix d'itinéraire sont figés ; le nom de rue dépend des tuiles
chargées (« Continue sur cette route » quand il n'est pas trouvé).

## Interface (hors carte) : comparateur sur la vraie app

`npm run preview`, puis http://localhost:8765/__lab/ : la vraie app (pont simulé) dans deux téléphones,
chacun avec une feuille candidate `lab/ui/themes/<id>.css` (liste dans `lab/ui/themes.json`) posée après
celles de l'app. Boutons : accueil, menu, bilan, recherche, choix, réglages, guidage, options, étapes,
jour/nuit. Intégrer une proposition validée = recopier sa feuille dans `app/assets/`.
