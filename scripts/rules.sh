#!/usr/bin/env bash
# Lists the product rules of finished phases that have no test. A phase is finished when its plan is
# in plans/archive/, and the plan names its rules under "Rules proven in this phase:". A test for
# R-09 has a name that starts with r09_ in Rust, or that holds R-09 in the app. The tests are listed
# by the test programs themselves, so one that is skipped or never runs does not count.
set -euo pipefail
cd "$(dirname "$0")/.."

shopt -s nullglob
plans=(plans/archive/phase-*.md)
if [[ ${#plans[@]} -eq 0 ]]; then
  echo "No phase is finished yet, so there is no rule to look for."
  exit 0
fi

tests=$(mktemp -d)
trap 'rm -rf "$tests"' EXIT
cargo test --workspace --locked --quiet -- --list --format terse > "$tests/rust-all"
cargo test --workspace --locked --quiet -- --list --format terse --ignored > "$tests/rust-ignored"
# Not through a pipe further down: a reader that has found its line would end the writer, and that
# would look like a rule without a test.
grep -vxFf "$tests/rust-ignored" "$tests/rust-all" > "$tests/rust" || true
(cd frontend && pnpm exec vitest list) > "$tests/app"
(cd frontend && pnpm exec playwright test --list) >> "$tests/app"

missing=0
for plan in "${plans[@]}"; do
  rules=$(sed -n '/^Rules proven in this phase:/,/^$/p' "$plan" | grep -Eo 'R-[0-9]{2}' | sort -u || true)
  if [[ -z $rules ]]; then
    if ! grep -q '^Rules proven in this phase: none' "$plan"; then
      echo "$plan does not say \"Rules proven in this phase:\". Name them, or write none." >&2
      missing=$((missing + 1))
    fi
    continue
  fi
  for rule in $rules; do
    if ! grep -Eq "(^|::)r${rule#R-}_" "$tests/rust" &&
      ! grep -Eq "$rule\b" "$tests/app"; then
      echo "$rule has no test. ($plan)" >&2
      missing=$((missing + 1))
    fi
  done
done

echo "Finished phases: ${#plans[@]}. Missing: $missing."
[[ $missing -eq 0 ]]
