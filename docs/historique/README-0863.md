# Hypercruise 0.8.63 — panneau dépliable et trafic dans les paramètres

Version Android 72, 23 octobre 2026. APK signé avec le certificat habituel.

- Le panneau « Choisis ta route » se replie automatiquement après chaque calcul ou recalcul réussi. La carte dispose de plus de place ; le trajet sélectionné, sa durée, sa distance et « C’est parti » restent visibles.
- Toucher la poignée déplie ou replie le panneau. Le glissement vers le haut ou vers le bas fonctionne aussi. Au clavier : Entrée, flèche haut et flèche bas.
- Déplié, le panneau permet de faire défiler les trois trajets et leurs détails, avec le bouton de départ maintenu en bas. Le résumé de départ/destination s’efface pendant le dépliage puis revient au repli.
- Le choix d’une autre route actualise le résumé compact. Les messages de calcul restent visibles dans ce résumé pendant la recherche.
- Le bouton trafic a été supprimé de la carte. Les deux réglages de trafic, l’actualisation, l’état de connexion et les options TomTom se trouvent dans la section dépliable « Trafic » des **Paramètres**.
- Le menu principal porte désormais l’entrée « Paramètres ». Pendant la navigation, « Options → Paramètres » permet d’accéder aux mêmes réglages. Masquer ou afficher le trafic ne coupe pas la navigation.

## Vérification

Le test navigateur `tests/navigation-browser-0863.cjs` passe sur les sources et sur les modules réellement extraits de l’APK signé : repli après calcul et recalcul, gestes tactiles CDP sur la poignée, clavier, contenu défilable et bouton de départ visible sur écrans 360×640, 393×852 et 709×1536. Il vérifie aussi le trafic depuis les paramètres avant et pendant la navigation, l’absence de bouton trafic sur la carte, le rafraîchissement et les interrupteurs, la caméra libre, les flèches, le compteur et les zones de danger. Les réponses du moteur natif sont simulées dans ces tests d’interface.

Les 4 139 contrôles tarifaires ciblés passent aussi sur les modules embarqués. Signature, manifeste 0.8.63/code 72 et intégrité des 198 ressources vérifiés. Pas d’essai physique sur téléphone dans cette session.

Les moteurs d’itinéraire, de consommation et les données de péages de la 0.8.62 sont conservés. Les limites tarifaires sont détaillées dans `README-0862.md`.

La sauvegarde du projet exclut les secrets de signature, les cartes téléchargées, les captures de test et les documents tiers bruts. Compilation : `HYPER_SDK=/chemin/sdk bash build.sh`, avec les dépendances décrites dans `security/package-lock.json` et un certificat privé de signature.
