## État de la migration

- **Sources récupérées** : 0.8.25 complète (Java, JS, moteur, tests).
- **Versions 0.8.30 → 0.8.49** : seulement les APK, avec du JS minifié. Les assets 0.8.49 reformatés sont dans `reference/` pour réintégrer les fonctions trafic, recherche et durcissement. Le Java n'existe qu'en `classes.dex` (R8).
- **0.8.60** : seulement les notes (`docs/notes/0.8.60.md`). Le ZIP source mentionné dans les notes n'a pas été récupéré.
- **Clés** : aucune clé privée n'a été récupérée. Empreintes SHA-256 des certificats :
  - 0.8.0 : `FD:E4:14:E8:…:5A:62:52` (CN=Hypercruise Personal App)
  - 0.8.30 → 0.8.49 : `67:1D:42:5A:…:D4:D3:D9:29`

  Sans la clé `67:1D…`, un APK recompilé ne peut pas mettre à jour l'app installée sur le téléphone. Il faut soit désinstaller l'app (et perdre ses données), soit récupérer `hypercruise.p12` et `password.txt` depuis l'environnement ChatGPT Work.
