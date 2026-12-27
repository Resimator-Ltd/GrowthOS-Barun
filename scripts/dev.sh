#!/usr/bin/env bash
# Starts the api, the worker and the frontend together. Ctrl-C stops all three.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build --locked
trap 'trap - EXIT; kill 0' EXIT INT TERM

target/debug/growthos api &
target/debug/growthos worker &
(cd frontend && pnpm dev) &
# When one of them stops, stop the others.
wait -n
