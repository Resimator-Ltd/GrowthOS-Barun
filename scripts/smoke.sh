#!/usr/bin/env bash
# Looks from the outside whether a server with Growth OS answers as it should. Changes nothing there,
# and prints no address, because the logs of the pipeline are public.
#
#   scripts/smoke.sh https://ADDRESS [http://ADDRESS]
#
# SMOKE_CA names a certificate file to trust, for a rehearsal.
set -euo pipefail

page=${1:?the address of the page, with https}
host=${page#https://}
host=${host%%[:/]*}
plain=${2:-http://${page#https://}}
body=$(mktemp)
head=$(mktemp)
trap 'rm -f "$body" "$head"' EXIT
wrong=0

ask() { # address, then more for curl
  curl --silent --max-time 10 ${SMOKE_CA:+--cacert "$SMOKE_CA"} --output "$body" --dump-header "$head" \
    --write-out '%{http_code}' "$@" || true
}
says() { grep --quiet --ignore-case --extended-regexp "$1" "$head"; }
check() { # what should be so, then the command that proves it
  if "${@:2}"; then echo "ok     $1"; else echo "WRONG  $1"; wrong=1; fi
}
is() { [[ $1 == "$2" ]]; }
holds() { grep --quiet --fixed-strings "$1" "$body"; }

check "the page opens" is "$(ask "$page/")" 200
check "it is Growth OS" holds '<title>Growth OS</title>'
check "it may run only its own code" says "^content-security-policy: default-src 'none'; script-src 'self';"
check "browsers stay on https" says '^strict-transport-security: max-age=31536000'
check "no other site may frame it" says "frame-ancestors 'none'"
check "search engines leave it out" says '^x-robots-tag: noindex'
check "the page itself is asked for again" says '^cache-control: no-cache'
check "the front door does not tell its version" eval "! says '^server: .*[0-9]'"
script=$(grep --only-matching --extended-regexp '/assets/[^"]+\.js' "$body" | head -1 || true)

check "its code is there" is "$(ask "$page$script")" 200
check "and is kept, because its name changes" says '^cache-control: .*immutable'
check "code that is not there is not found" is "$(ask "$page/assets/none.js")" 404
check "a page inside opens directly" is "$(ask "$page/overview")" 200
check "and is the same page" holds '<title>Growth OS</title>'

check "the api is well" is "$(ask "$page/api/v1/health")" 200
check "and its answers are not kept" says '^cache-control: no-store'
check "with the same rules as the page" says "frame-ancestors 'none'"
check "and never taken for something else" says '^x-content-type-options: nosniff'
check "a stranger gets nothing" is "$(ask "$page/api/v1/settings")" 401
check "http leads to https" is "$(ask "$plain/overview")" 301
check "on the same address" says "^location: https://${host//./\\.}/overview"

if [[ $wrong -ne 0 ]]; then
  echo "The server does not answer as it should." >&2
  exit 1
fi
echo "All is well."
