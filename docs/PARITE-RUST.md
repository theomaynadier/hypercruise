# Parité fonctionnelle : application d'origine (WebView) → Rust

Référence : `app/assets/index.html` + `chrome.js` / `app.js`. ✅ fait · 🟡 partiel · ⬜ à faire.

## Planification
- ✅ Départ / arrivée avec suggestions (géocodage), inversion, point sur la carte (clic droit)
- ✅ Options Sans péage / Sans autoroute / Gros axes / Extremiling
- ✅ Cartes Éco · Compromis · Rapide + autres compromis, résultats progressifs
- ⬜ « Ma position » comme départ (GPS réel)
- ✅ Détail d'une carte : gain vs Rapide, coûts, péages (barrières + sections), profil d'altitude, étapes, export GPX
- ⬜ Diagnostic du modèle physique (`diagnostic`), export de la trace et du plan
- ⬜ Phrase du copilote (`routeSay`, `copilotTip`), note de référence, ligne « route » (`routeLine`)
- ⬜ Plan restauré au lancement (`hc.last`)

## Accueil, bilan, historique
- ✅ Accueil : salutation, économie du mois, anneau d'objectif, recherche, Maison/Travail, récents avec gain
- ✅ Bilan : mois, objectif modifiable, barres par semaine, badges, km
- ✅ Historique : trajets terminés, destinations (réutilisables)
- ✅ Trajet enregistré à l'arrivée (gain face au Rapide si les coûts sont complets)
- ⬜ Dernier mois / mois précédents, carte d'arrivée détaillée (`arrivalCard`, `arrivalMonth`)

## Réglages
- ✅ Véhicule (nom, conso, prix, masses, classe de péage), préférences, voix, cap en haut, Maison/Travail
- ⬜ Apparence clair / sombre / auto, thème tunnel
- ⬜ Trafic (clé TomTom, calcul tenant compte du trafic)
- ⬜ Données : installer / importer des cartes RD5, état
- ⬜ Export GPX / trace / plan, diagnostic, enregistreur de trace (`hc.trace`)

## Guidage
- ✅ Guidage simulé : manœuvres, reste, limitation, recalcul sur écart, arrivée
- ⬜ GPS réel (Android `LocationListener`, desktop gpsd)
- ⬜ Voix (TTS Android / desktop), aperçu de la voix
- ⬜ Conseils de vitesse Éco (`speedAdvice`, `speedCoach`), coût en direct (`navLive`)
- ⬜ Zones de danger / radars (`danger-*.js`)
- ⬜ Trafic : bandeau, recalcul, déviation (`traffic-*.js`)
- ⬜ Liste des routes pendant le guidage (`navRoutes`), étapes, péages en cours
- ⬜ Caméra libre / recentrage / perspective 3D (`perspective`, `recenter`, `heading`)
- ⬜ Mode nuit automatique

## Application
- ⬜ Mise à jour automatique depuis les releases GitHub
- ⬜ Icône, marges système (insets), presse-papiers (Android)
