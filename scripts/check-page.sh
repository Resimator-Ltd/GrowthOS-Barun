#!/usr/bin/env bash
# Fails when the page that is built for production holds example data or pages for developers.
set -euo pipefail
cd "$(dirname "$0")/.."

built=frontend/dist
[[ -f $built/index.html ]] || { echo "There is no page in $built to check." >&2; exit 1; }

mark="Clinic reminders"
if ! grep --quiet --fixed-strings "$mark" seed/example.json; then
  echo "The example data does not hold \"$mark\" any more, so this check proves nothing." >&2
  exit 1
fi
if grep --recursive --quiet --fixed-strings "$mark" "$built"; then
  echo "The page for production holds example data." >&2
  exit 1
fi
if [[ -e $built/design-system.html ]]; then
  echo "The page for production holds the page for developers." >&2
  exit 1
fi
