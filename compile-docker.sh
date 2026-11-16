#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
if [ ! -s signing/hypercruise.p12 ] || [ ! -s signing/password.txt ]; then
 echo 'Restore the existing private 0.8.25 signing files first; no new key will be generated.' >&2
 exit 2
fi
mkdir -p output
docker build -t hypercruise-0826-hardened .
docker run --rm -v "$PWD/signing:/work/signing:ro" -v "$PWD/output:/work/output" hypercruise-0826-hardened
