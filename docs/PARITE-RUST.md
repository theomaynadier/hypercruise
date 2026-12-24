# Parité fonctionnelle : application d'origine (WebView) → Rust

Référence : `main` (`app/assets/*.js`, `app/src/fr/hypercruise/*.java`). ✅ fait · 🟡 partiel · ⬜ à faire.
Mise à jour : 2026-12-24. « Vérifié » = test automatique ou essai sous xvfb / émulateur Android x86_64 ; aucun essai sur téléphone réel.

## Planification
- ✅ Départ / arrivée avec suggestions (géocodage), inversion, point sur la carte (clic droit)
- ✅ Options Sans péage / Sans autoroute / Gros axes / Extremiling
- ✅ Cartes Éco · Compromis · Rapide + autres compromis, résultats progressifs
- ✅ Détail d'une carte : gain vs Rapide, coûts, péages, profil d'altitude, étapes, export GPX
- ✅ « Ma position » comme départ (vérifié sur émulateur : permission + position simulée)
- ✅ Phrase du copilote, ligne « route », rappel « la dernière fois, l'Éco t'a fait gagner… »
- ✅ Export du plan + diagnostic du modèle physique (JSON, `Route` complet)
- 🟡 Plan restauré au lancement : départ et arrivée seulement (pas les routes calculées : il faut relancer Comparer)
- ✅ « Chercher d'autres compromis » : bouton du tiroir, jusqu'à 30 s de recherche en plus par appui ; essayé au clic (Pau → Toulouse : 2 autres compromis, puis 5)
- ✅ Compromis par échangeurs (`hc-core::interchanges`, absent de l'app d'origine) : mesures dans `bench/modes-rust.md`
- ✅ Annuler : arrêt dur du moteur (0,07 s mesuré) ; pendant un recalcul, tuile « Annuler » du panneau Navigation, essayée au clic : le trajet est gardé et le bandeau le dit

## Accueil, bilan, historique
- ✅ Accueil, bilan, historique, trajet enregistré à l'arrivée
- ✅ Mois précédents dans le bilan ; carte d'arrivée (destination, km, rôle, gain, bilan du mois)

- ✅ Mise en page d'origine : panneau glissant à crans, mascotte, icônes Phosphor, couleurs exactes jour/nuit
- ✅ Gamification (`hc-core::rewards`, absente de l'app d'origine) : niveaux, 10 succès, 8 tenues, répliques, bilan d'arrivée animé

## Réglages
- ✅ Véhicule, préférences, voix, cap en haut, Maison/Travail
- ✅ Apparence Auto / Jour / Nuit (soleil à la position) + thème tunnel ; carte et interface
- ✅ Trafic : interrupteur + clé TomTom ; sans clé rien n'est envoyé
- ✅ Données cartes : téléchargement (adresse fixe brouter.de) et import ZIP, retour arrière, reçus SHA-256
- 🟡 Vérification des cartes : en-tête + CRC de l'index ; le Java décode en plus tous les micro-caches
- ✅ Zones radar : interrupteur ; caméra inclinée 3D : interrupteur
- ✅ Enregistreur de trace GPS (GPX dans `<données>/traces`, point de reprise toutes les 30 positions)

## Guidage
- ✅ Guidage simulé, recalcul sur écart, arrivée, conseils de vitesse Éco, coût en direct, liste des routes, caméra libre
- ✅ Voix, GPS réel bureau (gpsd, rejeu GPX) ; GPS Android vérifié sur émulateur (position simulée), son non vérifié
- ✅ Extremiling `adaptive-70` (plafond Éco sur voie rapide, 70 ailleurs)
- ✅ Zones radar : parité JS sur un trajet de 13 zones ; bandeau + repères sur la carte (vérifié sous xvfb)
- 🟡 Trafic : moteur à parité JS (retard, litres, évitement, échantillonnage ; 1e-9) ; client TomTom écrit mais **jamais essayé avec une vraie clé** (vérifié : clé invalide → pas de plantage, plan identique). Pas de bandeau trafic pendant le guidage ; la déviation passe par le recalcul normal
- ✅ Caméra 3D inclinée (45°, perspective sur la carte et les tracés) ; flèche blanche de manœuvre posée sur le tracé
- ✅ Mode nuit automatique (soleil + tunnels)
- ✅ Service de premier plan Android (`GuidanceService.java`) : le guidage et la voix continuent écran éteint ou derrière une autre app. Vérifié sur émulateur avec un GPS simulé, jamais sur téléphone
- ✅ Changer de mode en route, péages du trajet, feuille de route
- ✅ Recalcul fidèle au trajet choisi (écart voulu avec l'app d'origine) : l'Éco sans péage le reste, le Compromis garde ses détours de péage, une adresse sur un îlot de voies n'empêche plus le recalcul. Mesures dans `bench/modes-rust.md`

## Application
- ✅ Mise à jour (GitHub Releases, dépôt public) : vérification au lancement puis toutes les 6 h (désactivable), bandeau avec notes, installation de l'APK sur Android par `DownloadManager` + installeur système. Vérifié sur émulateur jusqu'à l'invite « sources inconnues » (téléchargement de la vraie release OK) ; l'installation finale n'est pas vérifiée (APK debug signé autrement). Bureau : lien vers la page de la release. Pas de contrôle SHA-256 (la signature Android protège)
- ✅ Marges système Android (insets JNI, vérifié sur émulateur)
- ✅ Icône Android
- ⬜ Presse-papiers, export de fichier (Android)
- ⬜ Contrôle d'intégrité du build (`BuildIntegrity.java`, propre à l'APK Java)

## Tests
- ✅ `traffic_parity`, `danger_parity` (oracles JS : `rust/oracle/js/traffic.cjs`, `danger.cjs`), `hard_cancel_returns_quickly` (cartes requises), import ZIP réel (`HC_TEST_RD5`)
- ⬜ Branche Extremiling de `select` et `reroute.rs` sans oracle ; routes finales du plan non comparées à xray
