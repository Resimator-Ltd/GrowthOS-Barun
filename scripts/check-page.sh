#!/usr/bin/env bash
# Fails when the page that is built for production holds example data or pages for developers.
set -euo pipefail
cd "$(dirname "$0")/.."

built=frontend/dist
[[ -f $built/index.html ]] || { echo "There is no page in $built to check." >&2; exit 1; }

# Only tests may use the example data. This also covers the amounts, which the build writes in
# another way than the file does.
if grep --recursive --files-with-matches --extended-regexp "[./]seed/" frontend/src \
  --include="*.ts" --include="*.tsx" --exclude="*.test.ts" --exclude="*.test.tsx" >&2; then
  echo "The files above use the example data outside a test." >&2
  exit 1
fi

# And whichever way it came in: every text with two words and a capital letter. Two teams have the
# name of a page of the app, one has the name of a group on the page of costs, three buttons have words
# that the app or the design system has too, and two businesses say how much of them runs in the words of
# the map, so those eight prove nothing.
marks=$(mktemp)
trap 'rm -f "$marks"' EXIT
node --input-type=module --eval '
  import { readFileSync } from "node:fs";
  const marks = new Set();
  const look = (part) => {
    if (part && typeof part === "object") Object.values(part).forEach(look);
    else if (typeof part === "string" && / /.test(part) && /\p{Lu}/u.test(part)) marks.add(part);
  };
  look(JSON.parse(readFileSync("seed/example.json", "utf8")));
  const words = ["Idea factory", "R&D lab", "Sign in", "Start it", "Not now", "Partly running", "Fully running", "Headquarters and auditors"];
  for (const word of words) marks.delete(word);
  console.log([...marks].join("\n"));
' > "$marks"
if [[ $(wc -l < "$marks") -lt 20 ]]; then
  echo "The example data gave almost nothing to look for, so this check proves nothing." >&2
  exit 1
fi
if grep --recursive --text --word-regexp --fixed-strings --only-matching --no-filename --file="$marks" "$built" --include='*.js' --include='*.html' --include='*.css' >&2; then
  echo "The page for production holds the example data above." >&2
  exit 1
fi
if [[ -e $built/design-system.html ]]; then
  echo "The page for production holds the page for developers." >&2
  exit 1
fi
