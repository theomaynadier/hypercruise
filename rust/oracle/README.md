# Oracles de parité (réécriture Rust)

Le moteur Rust doit reproduire le moteur Java 0.8.90 à l'identique. Les références sont produites par
l'app actuelle, jamais écrites à la main.

## Tuiles RD5 du banc

`data/maps/benchmark-data/` (hors git). Le corpus xray n'utilise que deux tuiles. brouter.de les
régénère chaque semaine : les oracles ne valent que pour la copie figée ci-dessous.

| Tuile | Octets | SHA-256 | Téléchargée |
|---|---|---|---|
| W5_N40.rd5 | 91 998 274 | `cb148228c92bad30114fd287860902710abfdca76ed96477074fc8d4084efacf` | 2026-11-29 |
| E0_N40.rd5 | 120 452 251 | `68e755c7e27c0769053c7f430209565c8789359d8590a9faf969bc2091339364` | 2026-11-29 |

(`data/maps/map-pins.json` décrit une copie plus ancienne, plus téléchargeable.)

## Bandes du moteur (`XRAY_TAPE`)

```sh
python3 tests/corridors-0849/build.py --maps-dir "$PWD/data/maps/benchmark-data"   # compile le moteur Java
XRAY_TAPE=build/oracle-tape node tools/xray/xray.cjs --tag oracle                  # ≈ 1 h, 46 trajets
```

Chaque ligne de `build/oracle-tape/<trajet>[-extreme].jsonl` = `{kind, payload, result}` d'un appel
`localBegin` / `localJob` / `localEnd`, dans l'ordre. Le moteur Rust rejoue les requêtes dans le même
ordre (l'état de session — traces réutilisées par les jobs `fixed`/`splice` — se reconstruit ainsi) et
compare ses réponses. Les jobs dont le statut Java n'est pas `ok` (budget, annulation) dépendent du
temps machine : ils ne servent pas de référence.

## Contrôles déjà en place

- `crates/hc-brouter/tests/rd5_decode.rs` : chaque micro-cache des deux tuiles se décode au bit près
  jusqu'à son CRC ; nombre de cases, de nœuds et somme des identifiants identiques au décodeur Java
  (`MicroCache2`).
- `crates/hc-brouter/tests/expressions_parity.rs` : langage `.brf`. Sur le degré de Pau (W5_N40,
  lon −1..0, lat 43..44), les 97 576 jeux de tags vus par le validateur ont le même type d'accès que
  le Java ; pour les 3 373 jeux distincts, les 26 sorties des voies (sens direct et inverse) sont
  identiques **bit à bit**, ainsi que 480 évaluations de nœuds et les descriptions de tags. Trois
  oracles : profil thermique, profil temps, profil thermique avec réglages injectés
  (`avoid_toll`, `vmax=110`, `lab_driving_policy=1`, `force_main_axes`).
- `crates/hc-brouter/tests/graph_parity.rs` : graphe. Pour Pau, Biarritz, Toulouse et Gourette :
  appariement du point au réseau (crosspoint, nœuds, rayon et écart d'angle bit à bit), puis
  parcours en largeur de 4 000 nœuds avec chargement des cases à la demande et nettoyage des
  impasses (mode 2) : mêmes nœuds, mêmes liens dans le même ordre, même compteur `nodesCreated`.

## Régénérer les oracles Java

```sh
python3 tests/corridors-0849/build.py --maps-dir "$PWD/data/maps/benchmark-data"
J=build/oracle-java; mkdir -p $J && javac -cp build/session-0849/classes -d $J rust/oracle/java/*.java
java -cp build/session-0849/classes:$J CountNodes data/maps/benchmark-data/*.rd5
for p in hypercruise-306-thermal hypercruise-reference-temps; do
  java -cp build/session-0849/classes:$J ExprOracle app/assets/routing app/assets/routing/$p.brf \
    data/maps/benchmark-data/W5_N40.rd5 179 133 > rust/oracle/expressions/$p-pau.jsonl
done
java -cp build/session-0849/classes:$J ExprOracle app/assets/routing app/assets/routing/hypercruise-306-thermal.brf \
  data/maps/benchmark-data/W5_N40.rd5 179 133 avoid_toll=1 avoid_motorways=0 vmax=110 lab_driving_policy=1 \
  force_main_axes=1 > rust/oracle/expressions/hypercruise-306-thermal-pau-kv.jsonl
for spec in "pau -0.356401 43.318236" "biarritz -1.558755 43.483364" "toulouse 1.444 43.6045" "gourette -0.3369 42.9603"; do
  set -- $spec
  java -cp build/session-0849/classes:$J GraphOracle app/assets/routing app/assets/routing/hypercruise-306-thermal.brf \
    data/maps/benchmark-data $2 $3 4000 > rust/oracle/graph/$1.jsonl
done
```
