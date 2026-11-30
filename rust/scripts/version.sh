#!/usr/bin/env bash
# Passe le workspace Rust à une nouvelle version, crée le commit et le tag annoté `rs-vX.Y.Z[-alpha.N|-beta.N]`.
#   rust/scripts/version.sh 0.1.0-alpha.2
# La version de rust/Cargo.toml est la seule source (versionName/versionCode de l'APK, workflow de release).
# Le push reste manuel : git push --follow-tags
set -euo pipefail
V=${1:?usage : version.sh X.Y.Z[-alpha.N|-beta.N]}
V=${V#rs-v}; V=${V#v}
[[ $V =~ ^[0-9]+\.[0-9]+\.[0-9]+(-(alpha|beta)\.[0-9]+)?$ ]] || { echo "Version « $V » invalide"; exit 1; }
cd "$(dirname "$0")/.."
[ -z "$(git status --porcelain)" ] || { echo "Arbre de travail non propre : commite d'abord."; exit 1; }
git rev-parse -q --verify "refs/tags/rs-v$V" >/dev/null && { echo "Le tag rs-v$V existe déjà."; exit 1; }
sed -i "0,/^version = \".*\"$/s//version = \"$V\"/" Cargo.toml
cargo update --workspace --quiet
git add Cargo.toml Cargo.lock
git commit -m "Rust : version $V"
git tag -a "rs-v$V" -m "Hypercruise RS $V"
echo "Commit et tag rs-v$V créés. Publie avec : git push --follow-tags"
