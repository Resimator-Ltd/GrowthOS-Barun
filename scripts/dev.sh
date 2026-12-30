#!/usr/bin/env bash
# Starts the api, the worker and the frontend together. Ctrl-C stops all three, and so does any
# one of them stopping. Postgres and the mail catcher keep running: `docker compose down` stops them.
# Works with bash 3.2, the one on a Mac.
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

docker compose up --detach --wait --quiet-pull

# Settings for this machine only. One that is set already stays. The ports are unusual ones, 24680
# to 24684, so that other projects on the same machine are not in the way.
# Example data goes only into the two databases that belong to this machine: the one for trying things
# out, and the new one of the browser tests. Never into another one: that one can be real.
ours=postgres://growthos@127.0.0.1:24682
example=no
case ${GROWTHOS_DATABASE_URL:-} in
  '' | "$ours/growthos_e2e") example=yes ;;
esac
export GROWTHOS_ADDRESS=${GROWTHOS_ADDRESS:-127.0.0.1:24681}
export GROWTHOS_DATABASE_URL=${GROWTHOS_DATABASE_URL:-$ours/growthos}
export GROWTHOS_PUBLIC_URL=${GROWTHOS_PUBLIC_URL:-http://localhost:24680}
export GROWTHOS_OWNER_EMAIL=${GROWTHOS_OWNER_EMAIL:-owner@example.com}
export GROWTHOS_SMTP_URL=${GROWTHOS_SMTP_URL:-smtp://127.0.0.1:24683}
export GROWTHOS_MAIL_FROM=${GROWTHOS_MAIL_FROM:-Growth OS <growthos@example.com>}
# One for this machine, in the home folder, because every copy of the repository uses the same database.
export GROWTHOS_MASTER_KEY_FILE=${GROWTHOS_MASTER_KEY_FILE:-$HOME/.local/share/growthos/master-key}

cargo build --locked
if [[ ! -e $GROWTHOS_MASTER_KEY_FILE ]]; then
  mkdir -p "$(dirname "$GROWTHOS_MASTER_KEY_FILE")"
  target/debug/growthos new-master-key "$GROWTHOS_MASTER_KEY_FILE"
fi
if [[ $example == yes ]]; then
  GROWTHOS_EXAMPLE_DATA=yes target/debug/growthos example seed/example.json
fi

target/debug/growthos api &
pids+=($!)
target/debug/growthos worker &
pids+=($!)
# All programs on localhost share their cookies, whatever the port. With several projects on one machine they get longer
# than Node takes by itself, and then it answers with an empty page.
(cd frontend && NODE_OPTIONS="${NODE_OPTIONS:-} --max-http-header-size=262144" exec node_modules/.bin/vite) &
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
