#!/usr/bin/env bash
# Starts Postgres on this machine and waits until it answers. With GROWTHOS_TEST_DATABASE_URL set,
# as in CI, the tests use that one and nothing is started.
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ -z ${GROWTHOS_TEST_DATABASE_URL:-} ]]; then
  docker compose up --detach --wait --quiet-pull postgres
fi
