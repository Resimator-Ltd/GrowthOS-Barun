#!/usr/bin/env bash
# Starts the api, the worker and the frontend together. Ctrl-C stops all three, and so does any
# one of them stopping. Works with bash 3.2, the one on a Mac.
set -euo pipefail
cd "$(dirname "$0")/.."

pids=()
stop() {
  trap '' INT TERM HUP
  if [[ ${#pids[@]} -gt 0 ]]; then
    kill "${pids[@]}" 2>/dev/null || true
    wait || true
  fi
}
trap stop EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

cargo build --locked

target/debug/growthos api &
pids+=($!)
target/debug/growthos worker &
pids+=($!)
(cd frontend && exec node_modules/.bin/vite) &
pids+=($!)

while true; do
  for pid in "${pids[@]}"; do
    if ! kill -0 "$pid" 2>/dev/null; then
      echo "One of the programs stopped, so the others stop too." >&2
      exit 1
    fi
  done
  sleep 1
done
