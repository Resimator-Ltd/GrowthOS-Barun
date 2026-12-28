#!/usr/bin/env bash
# Builds the program as it is released, and fails when it holds code that is only for tests. Each
# such feature carries a text that no other code has.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build --release --locked
program=target/release/growthos
[[ -f $program ]] || { echo "There is no $program to check." >&2; exit 1; }

# The linker drops code that nothing calls yet, so the features are looked at as well.
if cargo tree --locked --edges normal,features --prefix none | grep --quiet 'feature "testing"'; then
  echo "The released program is built with a feature that is only for tests." >&2
  exit 1
fi

marks=(
  # The test databases of the store
  growthos_template_
  # The service that only remembers what it was told
  growthos_fake_service
)
for mark in "${marks[@]}"; do
  # The text must still be in the source, or this check would pass by looking for nothing.
  if ! grep --recursive --quiet --fixed-strings "$mark" crates/*/src; then
    echo "No source holds \"$mark\" any more, so this check proves nothing. Update it." >&2
    exit 1
  fi
  if grep --quiet --fixed-strings --binary-files=text "$mark" "$program"; then
    echo "The released program holds \"$mark\", which is only for tests." >&2
    exit 1
  fi
done

# The example data is read from its file. Its first line says what it is, and is in the program only
# when the file was built into it.
mark="The invented example data of"
if ! grep --quiet --fixed-strings "$mark" seed/example.json; then
  echo "The example data does not say \"$mark\" any more, so this check proves nothing. Update it." >&2
  exit 1
fi
if grep --quiet --fixed-strings --binary-files=text "$mark" "$program"; then
  echo "The released program holds the example data." >&2
  exit 1
fi
echo "The released program holds nothing made for tests, and no example data."
