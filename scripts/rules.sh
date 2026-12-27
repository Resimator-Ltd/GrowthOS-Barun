#!/usr/bin/env bash
# Lists the product rules of finished phases that have no test. A phase is finished when its plan is
# in plans/archive/, and the plan names its rules under "Rules proven in this phase:". A test for
# R-09 has a name that starts with r09_ in Rust, or with R-09 in the app.
set -euo pipefail
cd "$(dirname "$0")/.."

missing=0
finished=0
for plan in plans/archive/phase-*.md; do
  [[ -f $plan ]] || continue
  finished=$((finished + 1))
  rules=$(sed -n '/^Rules proven in this phase:/,/^$/p' "$plan" | grep -Eo 'R-[0-9]{2}' | sort -u || true)
  for rule in $rules; do
    name="r${rule#R-}_"
    if ! grep --recursive --quiet --include='*.rs' "fn $name" crates tests &&
      ! grep --recursive --quiet --extended-regexp --include='*.test.ts' --include='*.test.tsx' \
        --include='*.spec.ts' "(test|it)(\.each\(.*\))?\(['\"\`]$rule\b" frontend/src frontend/e2e; then
      echo "$rule has no test. ($plan)" >&2
      missing=$((missing + 1))
    fi
  done
done

echo "Finished phases: $finished. Rules without a test: $missing."
[[ $missing -eq 0 ]]
