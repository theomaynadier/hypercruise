#!/usr/bin/env bash
# Build release dans un conteneur (même chaîne que ./build.sh release).
set -euo pipefail
cd "$(dirname "$0")"
if [ ! -s signing/hypercruise.p12 ] || [ ! -s signing/password.txt ]; then
  echo 'Clé de signature historique absente de signing/ ; aucune clé ne sera créée.' >&2
  exit 2
fi
mkdir -p output
docker build -t hypercruise-hardened .
docker run --rm -v "$PWD/signing:/work/signing:ro" -v "$PWD/output:/work/output" hypercruise-hardened
