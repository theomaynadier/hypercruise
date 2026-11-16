# Hypercruise

Application Android de navigation et de calcul d'itinéraires économes : comparaison Éco / Compromis / Rapide (carburant + péages), basée sur un moteur BRouter embarqué et une interface WebView (Leaflet / MapLibre).

Package : `fr.hypercruise.app`. Le moteur BRouter est sous GPL-3.0 (voir `app/assets/vendor/`).

> Projet migré depuis un environnement ChatGPT Work. Le point de départ est le kit source **0.8.25**. Voir « État de la migration » ci-dessous.

## Arborescence

| Dossier | Contenu |
| --- | --- |
| `app/src/` | Code Android Java (`MainActivity`, `LocalEngine`, `LocalRouter`) |
| `app/engine-src/` | Moteur BRouter modifié (profils thermiques / cinématiques) |
| `app/assets/` | Interface web : `app.js`, `core.js`, `toll-*.js`, styles, vendor |
| `app/res/`, `app/AndroidManifest.xml` | Ressources Android |
| `security/` | Obfuscation (Terser, R8), contrôles de release |
| `tests/` | Tests JS/Java, fixtures, logs historiques |
| `tools/tolls/` | Génération des données de péage |
| `docs/` | Notes de version, compilation, design (mascotte, gamification) |
| `research/` | Laboratoire de recherche de variantes et prototype BRouter 306 (Valdurenque–Pau) |
| `reference/apk-0.8.49/` | Assets extraits de l'APK 0.8.49 puis reformatés, pour porter les évolutions postérieures à 0.8.25 |
| `releases/` | APK historiques (hors git) |
| `data/maps/` | Cartes RD5 Sud-Ouest pour les benchmarks (hors git, hashes dans `map-pins.json`) |

## Démarrage

```bash
source env.sh      # HYPER_SDK=~/Android/Sdk, HC_GRAPH=data/maps/benchmark-data
make setup        # vérifie le SDK et installe Terser (security/)
make test         # 9 suites JS
make build        # APK de dev -> output/Hypercruise-0.8.25.apk
make test-native  # contrôles natifs après build
make benchmark    # moteur réel sur les cartes RD5
```

Installation de l'environnement : voir [docs/ENVIRONNEMENT.md](docs/ENVIRONNEMENT.md).

## Signature

`build.sh` crée une clé dans `signing/` si aucune n'existe. **Cette clé n'est pas celle des APK déjà installés.** Voir la section « Clés » de l'état de la migration.

## État de la migration

- **Sources récupérées** : 0.8.25 complète (Java, JS, moteur, tests).
- **Versions 0.8.30 → 0.8.49** : seulement les APK, avec du JS minifié. Les assets 0.8.49 reformatés sont dans `reference/` pour réintégrer les fonctions trafic, recherche et durcissement. Le Java n'existe qu'en `classes.dex` (R8).
- **0.8.60** : seulement les notes (`docs/notes/0.8.60.md`). Le ZIP source mentionné dans les notes n'a pas été récupéré.
- **Clés** : aucune clé privée n'a été récupérée. Empreintes SHA-256 des certificats :
  - 0.8.0 : `FD:E4:14:E8:…:5A:62:52` (CN=Hypercruise Personal App)
  - 0.8.30 → 0.8.49 : `67:1D:42:5A:…:D4:D3:D9:29`

  Sans la clé `67:1D…`, un APK recompilé ne peut pas mettre à jour l'app installée sur le téléphone. Il faut soit désinstaller l'app (et perdre ses données), soit récupérer `hypercruise.p12` et `password.txt` depuis l'environnement ChatGPT Work.
