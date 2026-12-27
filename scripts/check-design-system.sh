#!/usr/bin/env bash
# Fails when frontend/vendor/growthos/ is not exactly the design system in design/.
set -euo pipefail
cd "$(dirname "$0")/.."

expected=$(mktemp -d)
trap 'rm -rf "$expected"' EXIT
cp design/design-system/tokens.css design/design-system/components/{bundle.css,bundle.js,index.d.ts} "$expected"
cp -R design/design-system/fonts "$expected/fonts"
# The note about the version is ours.
cp frontend/vendor/growthos/README.md "$expected"

diff --recursive "$expected" frontend/vendor/growthos
