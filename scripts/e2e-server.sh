#!/usr/bin/env bash
# Starts everything for the browser tests, with a new database of its own that holds the example data.
set -euo pipefail
cd "$(dirname "$0")/.."

docker compose up --detach --wait --quiet-pull
docker compose exec -T postgres psql --quiet --username growthos \
  --command 'drop database if exists growthos_e2e with (force)' \
  --command 'create database growthos_e2e'
export GROWTHOS_DATABASE_URL=postgres://growthos@127.0.0.1:24682/growthos_e2e
exec scripts/dev.sh
