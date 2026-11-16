# Environnement de build local

Testé le 16/11/2026 sur Linux avec : OpenJDK 21, Node 25, Python 3.14, Docker 29.

## SDK Android (sans Android Studio)

```bash
S=$HOME/Android/Sdk
mkdir -p $S/cmdline-tools && cd /tmp
curl -fL https://dl.google.com/android/repository/commandlinetools-linux-11076708_latest.zip -o cmdtools.zip
unzip -q cmdtools.zip && mv cmdline-tools $S/cmdline-tools/latest
yes | $S/cmdline-tools/latest/bin/sdkmanager --sdk_root=$S --licenses
$S/cmdline-tools/latest/bin/sdkmanager --sdk_root=$S 'platforms;android-35' 'build-tools;35.0.0'
```

Puis, dans le projet : `source env.sh && make setup`.

## Cartes

`data/maps/benchmark-data/{E0_N40,W5_N40}.rd5`, environ 210 Mo, hors git. Vérification :

```bash
sha256sum data/maps/benchmark-data/*.rd5   # comparer à data/maps/map-pins.json
```

Pour les recharger : `https://brouter.de/brouter/segments4/<fichier>`. Le contenu de ces URLs peut changer, donc il faut vérifier le hash.

## Alternative Docker

`make docker` (ou `bash compile-docker.sh`) construit une image avec le SDK et produit un APK renforcé. Cette voie exige une clé dans `signing/`.

## Installer sur le téléphone

```bash
adb install -r output/Hypercruise-0.8.25.apk
```

`-r` échoue si le certificat diffère de l'app installée (voir README, section Clés).
