# Source ce fichier : `source env.sh`
# Définit l'environnement de build local d'Hypercruise.
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
export HYPER_SDK="${HYPER_SDK:-$ANDROID_HOME}"
export HC_GRAPH="${HC_GRAPH:-$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/data/maps/benchmark-data}"
