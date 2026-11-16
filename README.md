# Hypercruise

GPS Android orienté économies de **carburant + péages** : calcul d'itinéraire local (moteur BRouter
embarqué), comparaison Éco / Compromis / Le plus rapide / Extremiling, guidage visuel et vocal.
Paquet `fr.hypercruise.app`. Les litres, durées et gains affichés sont des **estimations**.

| Document | Contenu |
|---|---|
| [docs/CAHIER-DES-CHARGES.md](docs/CAHIER-DES-CHARGES.md) | Vision produit, règles à protéger, modèle de calcul, cas concrets |
| [docs/AUDIT.md](docs/AUDIT.md) | Ce qui était mal fait en 0.8.71, ce qui est corrigé, ce qui reste |
| [docs/ENVIRONNEMENT.md](docs/ENVIRONNEMENT.md) | Installation du SDK Android et des outils |
| [docs/historique/](docs/historique/) | Notes de chaque ancienne version |

## Démarrer

```bash
make setup      # dépendances npm (outils de dev + transformateurs épinglés)
make test       # 33 suites unitaires, quelques secondes, sans clé ni SDK ni réseau
make preview    # l'interface dans un navigateur : http://localhost:8765
make dev        # APK de développement dans output/
```

| Commande | Rôle |
|---|---|
| `make test-ui` | Suites navigateur (Chrome requis, appels Android simulés) |
| `node tests/run.cjs --native` | Moteur réel sur cartes RD5 ; préparer avec `python3 tests/corridors-0849/build.py --maps-dir data/maps/benchmark-data` |
| `make format` | Formate JS, CSS, HTML et Java (Prettier) |
| `node tools/set-version.cjs 0.8.73 82` | Change la version partout ; `--check` vérifie l'alignement |
| `make release` | APK HARDENED distribuable ; exige la clé historique dans `signing/` |

## Deux builds

- **`./build.sh dev`** : paquet `fr.hypercruise.app.dev`, clé jetable créée dans `build/dev-key/`,
  JavaScript lisible, sans contrôle d'intégrité. S'installe **à côté** de l'app officielle, avec ses
  propres données (les cartes sont à réinstaller dans cette copie).
- **`./build.sh release`** : Terser + obfuscation sélective + R8, intégrité des assets et certificat
  épinglés. Refuse de tourner sans `signing/hypercruise.p12` et `signing/password.txt`. Ne jamais créer
  une nouvelle clé pour remplacer l'ancienne : elle ne mettrait pas à jour l'app déjà installée.

## Arborescence

| Dossier | Contenu |
|---|---|
| `app/src/` | Java Android : WebView, pont JS, GPS, moteur local, cartes, audio, trafic |
| `app/engine-src/` | BRouter modifié (modèle thermique et cinématique), GPL-3.0 |
| `app/assets/` | Interface et logique JS, profils de routage `routing/*.brf`, données de péage et radars |
| `tests/` | `run.cjs` + `suites.json` (suites qui font foi), `fixtures/`, `archive/` (essais historiques) |
| `security/` | Protection des assets, règles R8, contrôles de release |
| `tools/` | Aperçu navigateur, version, génération des données (péages, voix, routes) |
| `research/`, `reference/` | Laboratoire de variantes ; assets extraits de l'APK 0.8.49 |
| `evidence/`, `data/maps/`, `releases/`, `signing/` | Locaux, hors git : preuves, cartes RD5, APK, clés |
