# Hypercruise — prototype BRouter thermique corrigé

13 octobre 2026. Prototype local, APK et site inchangés.

## Résultat

Les deux trajets réels passent dans un délai borné, avec les exclusions demandées. Le modèle intègre maintenant un filtrage spatial du relief, un freinage anticipé dans les tronçons, les stops explicites et une préférence routière séparée du carburant. Cela ne valide ni les litres réels de la 306 ni un optimum global.

| Trajet | Distance | Calcul ordinateur | D+ affiché BRouter | Litres estimés non validés | Unclassified |
|---|---:|---:|---:|---:|---:|
| Pau–Ascain | 135.621 km | 4.11 s | 483 m | 6.520 L | 4.061 km |
| Pau–Montpellier sud | 419.396 km | 17.28 s | 2369 m | 19.065 L | 19.392 km |

Ancien prototype : 134,564 km / 448 m de D+ / 8,556 km unclassified pour Pau–Ascain ; 430,974 km / 1839 m / 26,124 km unclassified pour Montpellier sud. Le nouveau trajet long a davantage de dénivelé : il est estimé moins gourmand par le modèle corrigé, mais il ne démontre pas que ce compromis est bon pour la 306. Les litres avant/après viennent de versions différentes du simulateur : aucune économie réelle ne peut être déduite de leur différence.

## Corrections et formules

### Relief

Filtrage indépendant de l’historique de la recherche, sur la géométrie complète de chaque lien. On interpole le profil selon la distance, puis on applique neuf échantillons entre −40 et +40 m, pondérés 1,2,3,4,5,4,3,2,1. La fenêtre reste symétrique et se réduit près des extrémités. Les altitudes aux carrefours restent fixées. Une pente linéaire est conservée exactement ; les sommets peuvent être légèrement atténués. Cela ne remplace pas un modèle de terrain corrigé des ponts et des erreurs SRTM.

Sur un test synthétique de ±1 m tous les 10 m, le D+ passe de 99 à 4,56 m. Un relief triangulaire de 100 m sur 1 km conserve un sommet de 96,8 m. Ce sont des tests synthétiques, pas une validation des altitudes réelles.

| Trajet corrigé | D+ brut coordonnées | D+ effectivement utilisé par le modèle | D+ affiché historique |
|---|---:|---:|---:|
| Pau–Ascain | 926.5 m | 885.9 m | 483 m |
| Pau–Montpellier sud | 3578.5 m | 3432.2 m | 2369 m |

Le champ `modeled-ascent` expose désormais le D+ réellement simulé. Le D+ affiché BRouter utilise un autre filtrage : il ne doit pas être confondu avec le travail de montée. La correction locale n’enlève qu’environ 4 % du D+ brut de ces tracés. Le bruit situé aux carrefours et les erreurs de terrain restent à traiter.

### Anticipation

La vitesse en virage est limitée par sqrt(a_lat × rayon), avec a_lat = 1,5 m/s² et une approximation du rayon par les segments adjacents. Une passe arrière propage les limites de vitesse : v_entree <= sqrt(v_sortie² + 2 × b × distance), b = 0,5 m/s². La simulation avant respecte cette enveloppe et la puissance disponible ; elle ne facture plus systématiquement une accélération jusqu’à la cible juste avant chaque virage connu. Les stops imposent v=0, les feux ont leur limite et une attente attendue, sans trafic en direct.

L’anticipation est locale à un lien décodé, pas encore globale sur toute la route choisie. Le virage vers un autre lien et certains changements de priorité peuvent encore être traités tardivement. Le freinage est prescrit, pas optimisé comme une stratégie complète de roue libre.

### Carburant

Par cellule de distance : W_roues = max(0, (F_roulement + F_air + m g pente) × distance + Δ(½ m v²)). Litres = max((W_roues + P_aux × durée)/(rendement × énergie_par_litre), débit_ralenti × durée). Aucun crédit de récupération électrique. La montée coûte de l’énergie, la descente peut économiser du travail moteur mais n’annule pas automatiquement une montée précédente.

Paramètres inchangés : masse hypothétique 1300 kg, cible 65 km/h, force de roulement 153,036 N, coefficient air 0,39, auxiliaires 700 W, gazole 36 MJ/L, rendement effectif constant ≈0,2825, débit minimal provisoire 0,7 L/h, accélération 0,45 m/s², puissance disponible aux roues 58 kW. L’efficacité est ajustée sur l’hypothèse 3,5 L/100 km à 75 km/h sur le plat. Il manque une cartographie rendement/rapport/régime/charge mesurée pour la 306.

**Poids supplémentaire du temps : zéro.** Le carburant consommé pendant les attentes reste compté.

### Routes praticables et score

Les chemins track/path/footway/cycleway/steps/bridleway sont exclus même avec motorcar=yes, ainsi que les états smoothness explicitement très mauvais. Une route de qualité inconnue n’est pas déclarée impraticable. Les raccordements résidentiels et de service restent possibles.

Score = carburant_estimé / q_min + préférence / q_min + éventuels coûts natifs, avec q_min = débit_minimal / vitesse_maximale. La préférence vaut 0,003 L équivalent/km sur unclassified, 0,006 sur service et 0,002 sur résidentiel/living_street. **Ces unités équivalentes sont une préférence de sélection, jamais du carburant consommé ou une économie en euros.** Le multiplicateur thermal_local_preference permet de la désactiver.

Le jeu RD5 employé ne fournit pas les numéros de départementales, ni la largeur ou le nombre de voies. Unclassified ne veut pas dire communal ou mauvais. Cette préférence ne peut donc garantir « uniquement des D praticables ». Il faudra enrichir les données pour cette distinction ; aucun filtre de corridor strict n’a été réintroduit.

### Cache corrigé

Les sorties personnalisées de préférence et d’attente sont désormais enregistrées parmi les sorties des expressions mises en cache. Lire une variable intermédiaire après un résultat en cache pouvait donner une ancienne valeur. Des tests alternent les routes et les types de nœuds pour vérifier que les résultats restent corrects.

## Comparaisons internes

Même départ et arrivée demandés, exécutions locales séquentielles. « Sans corrections optionnelles » conserve les fixes communs de cache, stop et interdiction des chemins.

| Configuration Pau–Ascain | km | L estimés | Unclassified km | Calcul s |
|---|---:|---:|---:|---:|
| sans-corrections-optionnelles | 134.564 | 6.859 | 8.556 | 3.98 |
| preference-seule | 134.361 | 6.877 | 4.061 | 3.60 |
| altitude-seule | 134.566 | 6.821 | 8.556 | 3.84 |
| anticipation-seule | 135.621 | 6.567 | 4.061 | 4.02 |
| physique | 138.331 | 6.517 | 3.723 | 3.97 |
| complet | 135.621 | 6.520 | 4.061 | 4.11 |

Les configurations peuvent sélectionner des tracés différents : cette table combine l’effet du nouveau calcul et celui du choix de route. Les tests à géométrie fixe isolent le filtrage et le freinage. La dominance approximative du moteur explique aussi pourquoi un lancement avec préférence peut trouver une estimation de litres légèrement meilleure que le lancement sans préférence : on ne revendique pas un minimum garanti.

## Vérifications

28 contrôles Java passent : calibration supposée, coût de montée, absence de consommation négative en descente, ralenti, relances, segmentation uniforme, borne de coût, temps sans poids, virages, filtration du bruit, conservation des pentes et extrémités, symétrie, enveloppe de freinage, ralentissement anticipé, petit tronçon entre deux stops, préférence sans inflation des litres, cache, routes interdites et stop complet.

Le profil thermique désactivé reproduit exactement les coordonnées, le coût et l’énergie du témoin strict précédent. Aucun tronçon motorway/trunk, motorroad=yes, péage, chemin exclu n’apparaît dans les tracés corrigés selon les tags exportés. Cela est vérifié avec avoid_motorways=1 et avoid_toll=1 ; les options du futur APK ne sont pas modifiées ici.

Les calculs comprennent le démarrage de la JVM sur cet ordinateur, heap maximum 1,5 Gio, cache système potentiellement chaud, limite interne 30 s et plafond processus 40 s. Ce ne sont pas des mesures Android ni une garantie pour tous les trajets >200 km. Le point testé est Montpellier sud ; le problème ancien de raccordement de Montpellier centre demeure.

## Reprise

L’archive contient les sources Java de tous les modules compilés, le JAR exécutable, les profils, le patch, les tests, les comparaisons et les journaux. Les tuiles RD5 restent à télécharger séparément : URLs et SHA256 dans baseline/benchmark-summary.json. Code basé sur le commit BRouter 29898106b555e342ff3ade7ae3e9c1ae6644a43b ; licence upstream incluse.

Compilation locale avec Java 11+ (JDK nécessaire) : `bash build-prototype.sh`. Le benchmark utilise automatiquement build/classes et profiles dans l’archive décompressée. Exécution avec les profils et les données :

```bash
java -Xmx1536m -DmaxRunningTime=30 -jar Hypercruise-BRouter-306-prototype.jar benchmark-data profiles "lonlats=-0.3708,43.2944|-1.6204,43.3451&profile=hypercruise-306-thermal&alternativeidx=0&format=geojson&profile:avoid_motorways=1&profile:avoid_toll=1" resultat-pau-ascain
```

Le JAR est un prototype pour ordinateur, pas une APK. Avant intégration : améliorer le relief entre les liens, vérifier les classes/numéros routiers, puis calibrer la 306 sur des trajets observés et la consommation réelle.
