Hypercruise 0.8.37 — trafic dans le moteur

Temps et surconsommation provisoire corrigés par les vitesses exploitables. Coût = carburant estimé + péages identifiés. Recherche de variantes de contournement sur les grands axes.
Les données actuelles sont projetées avec un poids décroissant selon le temps avant passage, nul à partir d’une heure. Ce mécanisme ne constitue pas une prévision de disparition des bouchons. Couverture partielle et incertitude affichées.
En navigation, les observations actualisent l’estimation et peuvent proposer Recalculer. Aucun changement de trajet dû au trafic sans action explicite. Le recalcul GPS hors trajet reste actif.
Échantillonnage limité, cache 3 minutes et plafond natif 24 nouveaux appels Flow par 5 minutes. La couche visuelle conserve son seuil de 50 km et son cache séparé.
Tests : voir evidence/release-0837.json, browser-routing-0837-final.log, browser-gesture-0837-final.log, native-0837.log et traffic-route-live-0837.log.
Pas d’installation ni de lancement sur téléphone Android testé ici. Le classement peut exploiter des observations incomplètes ; l’optimum global n’est pas garanti.
La clé de signature n’est pas incluse dans cette sauvegarde. Voir SIGNING-RECOVERY.txt.
