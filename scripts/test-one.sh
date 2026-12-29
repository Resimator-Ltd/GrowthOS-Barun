#!/usr/bin/env bash
# Runs the tests that match one name, on both sides: a crate, a test file, or part of a test's
# name. Finding none is a failure: a filter that matches nothing must never look like a pass.
set -euo pipefail
cd "$(dirname "$0")/.."

name=${1:-}
if [[ -z $name || $name == -* ]]; then
  echo "Give the name of a crate, a test file or a test." >&2
  exit 2
fi
log=$(mktemp)
trap 'rm -f "$log"' EXIT
found=0

if [[ -f "crates/$name/Cargo.toml" ]]; then
  cargo test --locked --package "growthos-$name" 2>&1 | tee "$log"
elif [[ -f "tests/$name.rs" ]]; then
  cargo test --locked --test "$name" 2>&1 | tee "$log"
else
  cargo test --locked --workspace -- "$name" 2>&1 | tee "$log"
fi
if grep -Eq '^test result: .* [1-9][0-9]* passed' "$log"; then found=1; fi

# Files whose path contains the name, and tests whose name does. Each list is stored first, so
# that a list that fails stops the script.
cd frontend
pattern=$(printf '%s' "$name" | sed 's/[][\.*^$()+?{}|/]/\\&/g')
# A test of rule R-17 is called r17_ in Rust and has R-17 in its name in the app.
if [[ $name =~ ^r([0-9]{2})$ ]]; then pattern="R-${BASH_REMATCH[1]}\\b"; fi
files=$(pnpm exec vitest list --filesOnly "$name")
tests=$(pnpm exec vitest list --testNamePattern "$pattern")
if [[ -n $files ]]; then
  pnpm exec vitest run "$name"
  found=1
fi
if [[ -n $tests ]]; then
  pnpm exec vitest run --testNamePattern "$pattern"
  found=1
fi

if [[ $found -eq 0 ]]; then
  echo "No test matches \"$name\"." >&2
  exit 1
fi
