# Guidage — maquette précise (labo, 2026-11-18)

Suite du choix d'itinéraire. `npm run lab` → http://localhost:8800/lab/maquettes/guidage/ · capture
`design/captures/guidage-maquette-1.png`. Trajet en Éco (le rôle suivi donne la couleur).

## Décisions

- **Bandeau violet** (la marque), **flèche sur la couleur du rôle suivi** (Éco vert, Compromis jaune,
  Rapide rouge), distance en très gros, rue ; son dans le bandeau ; « puis … » accroché dessous.
- **Manœuvre imminente (≈ 50 m)** : tout le bandeau passe à la couleur du rôle, flèche blanche ; on sait
  qu'il faut agir sans lire. Voies conseillées quand la carte les connaît.
- **Tracé** dans la couleur du rôle ; vitesse en bas à gauche (anneau vert / orange / rouge comme
  aujourd'hui), panneau de limitation en coin ; nom de la rue au centre ; recentrer à droite.
- **Barre du bas sur une ligne** : arrêter (rouge doux) · arrivée en gros + puce du mode + reste ·
  options. Toucher l'arrivée ouvre la feuille de route.
- **Options** : Voix, Recalculer, Radars en tuiles (actives en violet), puis feuille de route, péages,
  paramètres ; « Terminer le trajet » à part, en rouge.
- **Arrivée** : le copilote fête le gain du trajet (déjà calculé par l'app, « à confirmer » s'il est
  inconnu) et l'avancée du mois ; un bouton.

## Limites

- Le tracé de guidage validé en 0.8.77 est bleu ; le passer à la couleur du rôle touche la carte
  validée : à confirmer par Théo.
- Voies conseillées : seulement si les données de voies existent sur le tronçon.

## Itération 2 (Théo : « pas mal mais pas extra »)

Ce qui fait la différence d'Hypercruise rendu visible en conduisant :
- **Vitesse + conseil Éco côte à côte** (« 47 km/h | Éco 50 ») ; au-dessus du conseil, la pastille passe
  à l'orange et le copilote dit « Lève le pied : 80 suffit ici » (le conseil existe déjà dans l'app).
- **Économie en cours** dans la barre du bas (« +3,20 € en Éco ») : **fonction nouvelle** (estimation au
  fil du trajet), à valider par Théo avant l'intégration.
- **Bandeau premium** : reflet, flèche plus grande, distance 46 px, **barre d'approche** qui se remplit
  jusqu'à la manœuvre (blanche quand le bandeau passe au vert).
- **Arrivée fêtée** : médaille qui se remplit autour du copilote, gain en très gros, litres en moins et
  total du mois, badge « Objectif du mois atteint ».
Capture `design/captures/guidage-maquette-2.png`.

## Itération 3 (avis demandé par Théo)

- **Bouton « arrêter » retiré de la barre du bas** : en bas à gauche, sous le pouce, un appui involontaire
  coupait le guidage en roulant. « Terminer le trajet » reste dans les options, isolé en rouge.
- **Numéro de route en plaque** (D jaune) devant le nom de rue, comme sur le panneau réel.
- **Voies plus grandes** à l'approche (38 px).
Capture `design/captures/guidage-maquette-3.png`.

## Décisions de Théo (2026-11-18)

- **Argent gagné en direct** pendant le guidage : **oui** (fonction nouvelle à intégrer).
- **Route de guidage à la couleur du mode** (Éco vert, Compromis jaune, Rapide rouge) : **oui, si le rendu
  est bon** sur la carte réelle — à vérifier sur captures jour/nuit avant de le livrer.
