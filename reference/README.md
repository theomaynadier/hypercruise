# Référence : APK 0.8.49 (HARDENED)

Ces assets web ont été extraits de `releases/Hypercruise-0.8.49-HARDENED.apk`, puis reformatés avec Prettier. Le code d'origine était minifié par Terser : la structure est conservée, mais certains noms locaux sont raccourcis et les commentaires ont disparu.

Ce dossier ne fait pas partie du build. Il sert à porter dans `app/assets/` les évolutions faites après 0.8.25 :

- `traffic.js`, `traffic-engine.js`, `traffic-tomtom.js` : trafic (0.8.30 et 0.8.32) ;
- `guidance-voice.js` : guidage vocal ;
- `toll-data.js` : données de péage nationales (1,8 Mo contre 37 Ko en 0.8.25) ;
- les changements dans `app.js`, `route-selector.js`, `local-planner.js` et `toll-cost.js`.

Le Java de ces versions (`LocalEngine` et `LocalRouter`) n'existe que sous forme de `classes.dex` obfusqué par R8. On peut le décompiler avec `jadx` si besoin.
