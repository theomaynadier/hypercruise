# Hypercruise 0.8.64 — arrivée et cagnotte du bilan

Version Android 73, 23 octobre 2026. Mise à jour signée avec le certificat habituel.

- À l’arrivée confirmée par le GPS, le trajet terminé est enregistré dans le bilan. L’écran d’arrivée reste visible environ deux secondes, puis la navigation se ferme et l’application revient à l’accueil.
- Le montant des économies estimées du mois apparaît directement sous « Mon bilan » à l’accueil. Le bilan, l’historique, la progression de l’objectif et les badges sont actualisés.
- Un message confirme le gain positif ajouté. Il s’agit de l’estimation du moteur, pas d’une mesure du carburant réellement consommé ni d’un transfert d’argent.
- Un identifiant unique de trajet empêche le double comptage lorsque plusieurs positions GPS, notifications d’arrivée ou actions de fermeture se succèdent. Le trajet est marqué enregistré après la sauvegarde locale réussie.
- Une démo ou un trajet interrompu avant l’arrivée ne crédite pas la cagnotte. Fermer la navigation revient aussi à l’accueil.
- Si l’estimation est indisponible, notamment après certains recalculs, le trajet reste dans l’historique avec « gain à confirmer » sans économie inventée. Les écarts estimés négatifs conservent leur signe dans le bilan net existant.

Le retour automatique est lié à la session courante : une ancienne notification d’arrivée ne peut pas fermer une nouvelle navigation. Le panneau dépliable, son repli après calcul et le trafic dans les paramètres de la 0.8.63 sont conservés.

## Vérification

Le test mobile `tests/navigation-browser-0864.cjs` couvre l’arrivée via le traitement de positions GPS simulées et le contrôleur de correspondance au trajet, un gain contrôlé de 2,75 €, le crédit unique, le retour automatique à l’accueil, l’affichage du montant dans le bilan, les exclusions démo/interruption, le gain inconnu et la conservation du bilan après rechargement. Il reprend aussi les tests du panneau tactile, des paramètres de trafic, de la caméra libre, des flèches, de la vitesse et des zones de danger. Les tests de l’interface utilisent des réponses natives simulées ; aucun essai physique sur téléphone dans cette session.

Signature, version 0.8.64/code 73 et intégrité des 198 ressources de l’APK vérifiées. Le moteur de calcul, les péages et la consommation ne changent pas.

La sauvegarde exclut les clés de signature, les cartes routières téléchargées, les captures des tests et les documents tiers bruts. Compilation : `HYPER_SDK=/chemin/sdk bash build.sh`, avec les dépendances décrites dans `security/package-lock.json` et un certificat privé de signature.
