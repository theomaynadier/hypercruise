# Plan de la réécriture Rust — à cocher

Objectif (Théo, 2026-12-24) : la version Rust ressemble à l'application principale « comme deux gouttes d'eau »,
propose toujours de vrais choix, et surtout un **Compromis qui esquive les péages en gardant les morceaux
d'autoroute gratuits**. Économiser du carburant sans rouler comme une tortue.

Une case est cochée seulement quand c'est **vérifié**, et la façon de vérifier est écrite à côté.
Rien ici n'a été essayé sur la route : aucun téléphone n'est relié à cette machine.

## 1. Moteur : les modes

- [x] Banc en ligne de commande sur de vraies cartes (`cargo run --release -p hc-ui --example trajets`) — *36 trajets relancés*
- [x] Graphe des échangeurs : prix exact entrée/sortie, détours locaux entre échangeurs, combinaison optimale — *`interchanges.rs`, corpus : Compromis moins cher en péage que le Rapide sur chaque trajet payant*
- [x] Un tronçon marqué « péage » dont le tarif officiel est 0 € compte comme gratuit (A64 Tarbes-Est ↔ Capvern) — *rejeu sans péage à 110 et 130 km/h corrigé et relancé*
- [x] Barrières (Muret, Lestelle) : sortir juste avant, reprendre juste après — *Pau → Toulouse : « contourne le péage de Muret » à l'écran*
- [x] Toujours Éco + Compromis + Rapide quand ils existent ; deux cartes au minimum, « même route » dite clairement — *36 trajets : trois cartes dès qu'il y a un péage, deux sinon*
- [x] « Sans péage » : aucune section payante, mais les autoroutes gratuites restent utilisées — *Pau ↔ Valdurenque et Pau → Toulouse : 0 €*
- [x] Une phrase par carte : où l'on sort, où l'on rentre, ce que ça rapporte — *capture Pau → Toulouse*
- [x] Pau ↔ Valdurenque, avec et sans péage, dans les deux sens — *`docs/bench/modes-rust.md`*
- [x] Le reste du corpus ne régresse pas (mesures dans `docs/bench/modes-rust.md`) — *corpus relancé : deux trajets changés, les deux corrigés*
- [x] Temps de calcul mesuré avant / après — *Pau → Valdurenque 20 s → 7,2 s sur 4 cœurs ; pic mémoire 1 355 → 656 Mo*

## 2. Interface : fidèle à l'application principale

Référence : `node tools/screens/tour.cjs` (58 écrans jour/nuit de la 0.8.90).

- [x] Icônes Phosphor et mascotte d'origine — *captures*
- [x] Accueil : carte plein écran, mascotte, « Bonsoir », anneau d'objectif, recherche, Maison/Travail, récents, bilan — *captures jour et nuit*
- [x] Menu, Mon bilan, Mes destinations, Mes trajets, Ton objectif, Réglages — *captures jour et nuit*
- [x] Recherche plein écran, puis carte « Ton trajet » avec Éco / Sans péage / Gros axes — *captures*
- [x] Choix : phrase du copilote, trois colonnes, « Démarrer en … », panneau déplié, compromis avec jauge — *captures jour et nuit*
- [x] Ton trajet en détail, péages et portions gratuites — *captures*
- [x] Guidage : bandeau violet, flèche bleue, vitesse + conseil, barre du bas, options de navigation — *captures en démo, jour et nuit*
- [x] Mode nuit identique — *captures ; violet du texte éclairci comme l'original*

## 3. Gamification (Bible de la mascotte)

- [x] XP et niveaux : chaque trajet terminé compte, quel que soit le mode ; jamais les kilomètres ni la vitesse — *tests de `rewards.rs`*
- [x] Succès, garage (apparences de la mascotte), cagnotte « économie estimée » — *tests et captures*
- [x] Répliques selon le trajet, sans répétition sur les 5 dernières arrivées — *test*
- [x] Écran d'arrivée animé, à l'arrêt seulement ; mascotte discrète et plaisanteries désactivables — *capture en démo ; réglages présents*
- [x] Ni démo ni doublon ne rapportent quoi que ce soit — *test `a_trip_rewards_once`*

## 4. Ce qui manquait à la parité

- [x] « Chercher d'autres compromis » — *bouton essayé au clic : Pau → Toulouse passe de 2 à 5 autres compromis*
- [x] Annuler un recalcul pendant le guidage — *essayé au clic : « Recalcul annulé. Je garde ton trajet. »*
- [x] Le recalcul garde le mode choisi — *banc `--recalcul` : l'Éco reste à 0 € de péage sur les 5 trajets essayés, voir `bench/modes-rust.md`*
- [x] Android : service de premier plan, icône, reprise après arrière-plan — *émulateur, GPS simulé : service actif et processeur maintenu écran éteint, annonce vocale jouée après l'extinction (journal), guidage retrouvé au retour. Le son n'a pas été écouté*
- [x] Android : panneaux et boutons hors des barres du système — *corrigé puis revu sur émulateur : accueil, recherche, planification, choix, guidage*
- [x] Android : téléchargement des cartes depuis l'app — *émulateur : 2 cartes (213 Mo) téléchargées et vérifiées, puis trajet calculé*

## 5. Vérification

- [x] `cargo fmt --check`, `clippy -D warnings`, `cargo test` — *tout passe ; oracles Java et JS régénérés sur les cartes actuelles*
- [x] Captures jour et nuit de chaque écran, comparées à l'original — *comparées à l'œil, écran par écran, pas chacun des 58 états ; seul écart voulu : « Le moteur local » est un texte à déplier dans le menu, pas une page*
- [x] APK de test construit par la CI, installé et utilisé sur émulateur (recherche, comparaison, guidage GPS)
- [ ] Essai sur un vrai téléphone, en roulant — *impossible depuis cette machine. Sans Vulkan, l'app plante au démarrage (vu sur émulateur)*
- [ ] APK signé — *la clé `~/hypercruise-rs.jks` est à créer par Théo*
