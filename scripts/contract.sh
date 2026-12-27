#!/usr/bin/env bash
# The document that describes the api is made from the Rust types, and the TypeScript types from the
# document (D5). Both are committed. `write` makes them again. `check` fails when they differ.
set -euo pipefail
cd "$(dirname "$0")/.."

mode=${1:-check}
committed=frontend/src/api
fresh=$(mktemp -d)
trap 'rm -rf "$fresh"' EXIT

cargo run --quiet --locked --package growthos-api --example openapi > "$fresh/openapi.json"
(cd frontend && pnpm exec openapi-typescript "$fresh/openapi.json" --immutable --output "$fresh/schema.d.ts" > /dev/null)

case $mode in
  write)
    cp "$fresh/openapi.json" "$fresh/schema.d.ts" "$committed/"
    ;;
  check)
    for file in openapi.json schema.d.ts; do
      if ! diff "$committed/$file" "$fresh/$file"; then
        echo "The api changed and $committed/$file did not. Run: just client" >&2
        exit 1
      fi
    done
    ;;
  *)
    echo "Say check or write." >&2
    exit 2
    ;;
esac
