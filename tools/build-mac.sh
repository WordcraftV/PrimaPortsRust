#!/bin/bash
# Construit l'image disque du Mac, pour les puces Apple et Intel. Usage : tools/build-mac.sh [dossier]
set -euo pipefail
cd "$(dirname "$0")/.."
out=${1:-out}
version=$(node -p "require('./package.json').version")
bundle=target/universal-apple-darwin/release/bundle
rm -rf "$bundle"

# Deux puces à construire, sur le Mac lent de GitHub : la dernière optimisation, qui relit tout le programme d'un bloc, est faite
# en parallèle : le fichier est un peu plus gros, et prêt bien plus tôt.
export CARGO_PROFILE_RELEASE_LTO=${CARGO_PROFILE_RELEASE_LTO:-thin}

# Tauri range les icônes de la fenêtre d'installation avec le Finder, sauf s'il se croit sur un serveur (« CI »). Le Finder
# d'un Mac de GitHub ne répond pas toujours du premier coup.
for attempt in 1 2 3; do
  if CI=false npx tauri build --target universal-apple-darwin; then break; fi
  [ "$attempt" -lt 3 ] || exit 1
  echo "nouvel essai ($attempt)"
  sleep 5
done

app="$bundle/macos/RustPorts.app"
codesign --verify --deep --strict "$app"
archs=$(lipo -archs "$app/Contents/MacOS/RustPorts")
[[ "$archs" == *x86_64* && "$archs" == *arm64* ]] || { echo "::error::Il manque une puce : $archs"; exit 1; }
mkdir -p "$out"
cp "$bundle"/dmg/*.dmg "$out/RustPorts-$version.dmg"
ls -la "$out"
