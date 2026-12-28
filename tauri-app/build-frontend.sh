#!/usr/bin/env bash
# Assemble Tauri frontendDist from the committed OpenUI bundle parts
# (companion/assets, identical to openui/m4-bundle.js|css; run
# ./build-web.sh first if openui/m4.jsx changed).
set -euo pipefail
cd "$(dirname "$0")/.."
cat companion/assets/app-0.js.part companion/assets/app-1.js.part companion/assets/app-2.js.part > tauri-app/dist/app.js
cp companion/assets/app.css tauri-app/dist/app.css
echo "tauri frontend: $(wc -c < tauri-app/dist/app.js) js, $(wc -c < tauri-app/dist/app.css) css"
