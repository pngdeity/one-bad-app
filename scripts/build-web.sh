#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT_DIR}"

echo "==> Building hole-wasm with wasm-pack"
wasm-pack build crates/hole-wasm \
  --target web \
  --release \
  --out-dir "${ROOT_DIR}/web/src/wasm" \
  --no-pack

echo "==> Installing workspace npm dependencies (if needed)"
if [[ ! -d node_modules ]]; then
  npm install
fi

echo "==> Building static multi-app web bundle with Vite"
npm --workspace=web run build

echo "==> Syncing web/dist -> android/app/src/main/assets/www"
ANDROID_WWW="${ROOT_DIR}/android/app/src/main/assets/www"
rm -rf "${ANDROID_WWW}"
mkdir -p "${ANDROID_WWW}"
cp -a "${ROOT_DIR}/web/dist/." "${ANDROID_WWW}/"

echo "Done! Static web bundle: ${ROOT_DIR}/web/dist/"
echo "Synced Android assets:   ${ANDROID_WWW}/"
