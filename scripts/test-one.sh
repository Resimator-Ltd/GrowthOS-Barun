#!/usr/bin/env bash
# Runs the tests that match one name, on both sides. Finding none is a failure: a filter that
# matches nothing must never look like a pass.
set -euo pipefail
cd "$(dirname "$0")/.."

name=${1:?"Give the name of a test, a test file or a crate."}
log=$(mktemp)
trap 'rm -f "$log"' EXIT
found=0

# A crate's own name runs all of its tests. Anything else is matched against test names.
if [[ -f "crates/$name/Cargo.toml" ]]; then
  cargo test --locked --package "growthos-$name" 2>&1 | tee "$log"
else
  cargo test --locked --workspace -- "$name" 2>&1 | tee "$log"
fi
if grep -Eq '^test result: .* [1-9][0-9]* passed' "$log"; then found=1; fi

# Vitest matches a file by its path, or a test by its name.
cd frontend
if [[ -n $(pnpm exec vitest list --filesOnly "$name") ]]; then
  pnpm exec vitest run "$name"
  found=1
elif [[ -n $(pnpm exec vitest list --testNamePattern "$name") ]]; then
  pnpm exec vitest run --testNamePattern "$name"
  found=1
fi

if [[ $found -eq 0 ]]; then
  echo "No test matches \"$name\"." >&2
  exit 1
fi
