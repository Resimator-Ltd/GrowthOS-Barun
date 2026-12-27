#!/usr/bin/env bash
# Looks for secrets in every commit of this branch, merges included, with gitleaks. Go checks that the program it
# downloads is the published one. What is found is not printed.
set -euo pipefail
cd "$(dirname "$0")/.."

go run github.com/zricethezav/gitleaks/v8@v8.30.1 git . --no-banner --redact --log-opts="--diff-merges=first-parent HEAD"
