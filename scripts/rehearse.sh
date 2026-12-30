#!/usr/bin/env bash
# Starts Growth OS as on a server, from the images of the Dockerfile, and looks at it from the outside.
# The database wants encryption and gives no administrator rights, like a hosted one. For Linux, where
# a container can stand on the network of the machine. Leaves nothing behind.
#
# With GROWTHOS_WEB_IMAGE and GROWTHOS_PROGRAM_IMAGE set, those are used and nothing is built.
set -euo pipefail
cd "$(dirname "$0")/.."

page=https://localhost:24686
plain=http://localhost:24685
here=$(mktemp -d)
chmod 755 "$here"
export GROWTHOS_REHEARSAL=$here
export GROWTHOS_SETTINGS=$here/settings GROWTHOS_DATABASE_CA=$here/authority.pem GROWTHOS_KEYS=$here/keys
export GROWTHOS_HOST=localhost GROWTHOS_ACME_TERMS="not asked in a rehearsal"
if [[ -z ${GROWTHOS_WEB_IMAGE:-} || -z ${GROWTHOS_PROGRAM_IMAGE:-} ]]; then
  export GROWTHOS_WEB_IMAGE=growthos-web GROWTHOS_PROGRAM_IMAGE=growthos-program
  docker build --quiet --target web --tag "$GROWTHOS_WEB_IMAGE" .
  docker build --quiet --target program --tag "$GROWTHOS_PROGRAM_IMAGE" .
fi

server() { docker compose --project-name growthos-rehearsal --file deploy/compose.yml --file deploy/rehearsal.yml "$@"; }
end() {
  local code=$?
  if [[ -n ${crowd:-} ]]; then kill "$crowd" 2>/dev/null || true; fi
  if [[ $code -ne 0 ]]; then server logs --no-color --tail 40 >&2 || true; fi
  server down --volumes --timeout 3 >/dev/null 2>&1 || true
  rm -rf "$here"
  exit "$code"
}
trap end EXIT

# An authority for the day, and what it signs.
key=(-newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes)
openssl req -x509 "${key[@]}" -days 2 -subj /CN=rehearsal -keyout "$here/authority.key" \
  -out "$here/authority.pem" 2>/dev/null
sign() { # name of the files, name of the machine
  openssl req "${key[@]}" -subj "/CN=$1" -keyout "$here/$1.key" -out "$here/$1.csr" 2>/dev/null
  openssl x509 -req -days 2 -in "$here/$1.csr" -CA "$here/authority.pem" -CAkey "$here/authority.key" \
    -CAcreateserial -extfile <(echo "subjectAltName=DNS:$2") -out "$here/$1.pem" 2>/dev/null
}
sign server localhost
sign database database.rehearsal

cat > "$here/database.sh" <<'SCRIPT'
# The files belong to whoever rehearses, and Postgres wants its key for itself.
cp /rehearsal/database.pem /rehearsal/database.key /tmp/
chown postgres /tmp/database.*
chmod 600 /tmp/database.key
cat > /docker-entrypoint-initdb.d/host.sql <<'SQL'
create role host_admin login password 'rehearsal' createrole createdb;
create database growthos owner host_admin;
SQL
exec docker-entrypoint.sh postgres -c ssl=on -c ssl_cert_file=/tmp/database.pem -c ssl_key_file=/tmp/database.key
SCRIPT
cat > "$here/settings" <<SETTINGS
GROWTHOS_DATABASE_URL=postgres://host_admin:rehearsal@database.rehearsal/growthos?sslmode=verify-full&sslrootcert=/database-ca.pem
GROWTHOS_PUBLIC_URL=$page
GROWTHOS_OWNER_EMAIL=owner@example.com
GROWTHOS_SMTP_URL=smtp://127.0.0.1:1025
GROWTHOS_MAIL_FROM=Growth OS <growthos@example.com>
SETTINGS

# The program has a user of its own, and whoever rehearses may not give a folder away. On a server it belongs to that
# user alone, see docs/runbook.md.
mkdir "$here/keys"
chmod 777 "$here/keys"
# Without its master key the program does not start, and says which setting it is.
said=$(server run --rm --no-deps --quiet-pull worker 2>&1 || true)
[[ $said == *GROWTHOS_MASTER_KEY_FILE* ]] || { echo "It does not say that the master key is missing: $said" >&2; exit 1; }
server run --rm --no-deps key new-master-key /keys/master-key >/dev/null 2>&1
[[ $(stat --format %a "$here/keys/master-key") == 600 ]] || { echo "Others may read the master key." >&2; exit 1; }
echo "The master key is made"

server up --detach --quiet-pull 2>&1 | tail -3
ask() { curl --silent --max-time 5 --cacert "$here/authority.pem" --output /dev/null --write-out '%{http_code}' "$@" || true; }
for _ in $(seq 60); do
  [[ $(ask "$page/api/v1/health") == 200 ]] && break
  sleep 1
done

SMOKE_CA=$here/authority.pem scripts/smoke.sh "$page" "$plain"

# The worker reaches the same database, and nothing goes wrong in it.
for _ in $(seq 20); do
  said=$(server logs --no-color worker 2>&1)
  [[ $said == *"worker started"* ]] && break
  sleep 1
done
sleep 3
said=$(server logs --no-color worker 2>&1)
[[ $said == *"worker started"* && $said != *"could not"* && $said != *"stopped"* ]] || { echo "The worker does not work: $said" >&2; exit 1; }
[[ $(docker inspect --format '{{.RestartCount}}' "$(server ps --quiet worker)") == 0 ]] || { echo "The worker started more than once." >&2; exit 1; }
echo "The worker works"

# The program does not talk to a database whose certificate is for another machine, or signed by someone
# else. Either would let a stranger on the way listen.
refused() { # what is wrong, then the address of the database
  local said
  said=$(timeout 20 docker run --rm --network growthos-rehearsal_inside --env-file "$here/settings" \
    --env "GROWTHOS_DATABASE_URL=postgres://host_admin:rehearsal@$2" \
    --env GROWTHOS_MASTER_KEY_FILE=/keys/master-key --volume "$here/keys:/keys:ro" \
    --volume "$here/authority.pem:/database-ca.pem:ro" "$GROWTHOS_PROGRAM_IMAGE" api 2>&1 || true)
  [[ $said == *"invalid peer certificate"* ]] || { echo "Taken for the database: $1. $said" >&2; exit 1; }
  echo "Not taken for the database: $1"
}
refused "a certificate for another machine" \
  "other.rehearsal/growthos?sslmode=verify-full&sslrootcert=/database-ca.pem"
refused "a certificate of an unknown authority" "database.rehearsal/growthos?sslmode=verify-full"

# In a browser, on the page as it is built, with the headers of the front door, and with the example data
# that staging has too. The journey of a question is not among them: its agent works only on the database
# of `just e2e`.
if [[ ${1:-} == browser ]]; then
  # The command of the runbook. With a real address, because the program is less strict about localhost.
  GROWTHOS_EXAMPLE_FILE=$PWD/seed/example.json server run --rm --env GROWTHOS_EXAMPLE_DATA=yes \
    --env GROWTHOS_PUBLIC_URL=https://staging.example.com example
  (cd frontend && GROWTHOS_E2E_URL=$page GROWTHOS_E2E_MAIL=http://172.30.41.2:8025 pnpm exec playwright test api settings shell sign-in)
fi

# A visitor who makes up an address for each try is still one visitor, and has ten tries.
answers=
for try in $(seq 12); do
  answers+="$(ask --header "X-Forwarded-For: 198.51.100.$try" --header "Origin: $page" \
    --json '{"email":"stranger@example.com"}' "$page/api/v1/auth/link") "
done
echo "Twelve tries under twelve made-up addresses: $answers"
[[ $answers == *"204 "* && $answers == *"429 " ]] || { echo "A made-up address is believed." >&2; exit 1; }
other=$(ask --interface 127.0.0.3 --header "Origin: $page" --json '{"email":"stranger@example.com"}' \
  "$page/api/v1/auth/link")
echo "Another visitor after that: $other"
[[ $other == 204 ]] || { echo "All visitors count as one." >&2; exit 1; }

# One visitor opens thousands of connections and never finishes a word on them. The others still get in.
(ulimit -n "$(ulimit -Hn)"; exec node scripts/rehearse-crowd.mjs 127.0.0.4 24685 24686) > "$here/held" & crowd=$!
sleep 4
others=
for try in $(seq 40); do
  others+="$(ask --interface 127.0.0.5 "$page/api/v1/health") "
  sleep 0.2
done
echo "Forty visits of another one while the first crowds the door: $(tr ' ' '\n' <<< "$others" | sort | uniq -c | tr '\n' ' ')"
kill "$crowd" 2>/dev/null || true
wait "$crowd" 2>/dev/null || true
held=$(cat "$here/held")
echo "Connections that the first one could hold: $held"
[[ -z ${others//200 /} && $held -gt 0 && $held -le 64 ]] || { echo "One visitor shuts the others out." >&2; exit 1; }

# Too many requests at once are held back, and the page is well again after that.
many=$(seq 400 | xargs -P 60 -I{} curl --silent --cacert "$here/authority.pem" --output /dev/null \
  --write-out '%{http_code}\n' "$page/api/v1/health" | sort | uniq -c | tr '\n' ' ')
echo "Four hundred requests at once: $many"
[[ $many == *" 429"* ]] || { echo "One visitor may ask without an end." >&2; exit 1; }
sleep 4
[[ $(ask "$page/api/v1/health") == 200 ]] || { echo "The page did not recover." >&2; exit 1; }

# Another master key takes the place of the first, with the command of the runbook. Then it has to start with that.
# Which one the vault is locked with stands in the database, counted from 1.
which_key() {
  server exec -T database psql -U postgres -d growthos -tAc "select key_version from app.secrets where kind = 'check'"
}
[[ $(which_key) == 1 ]] || { echo "The vault is not locked with the first master key." >&2; exit 1; }
said=$(server run --rm key change-master-key 2>&1) || { echo "The master key cannot be changed: $said" >&2; exit 1; }
[[ $(which_key) == 2 ]] || { echo "The master key is still the old one: $said" >&2; exit 1; }
echo "The master key is changed"

# It stops when asked, and starts again with what it had.
server restart --timeout 10 api worker >/dev/null 2>&1
for _ in $(seq 30); do [[ $(ask "$page/api/v1/health") == 200 ]] && break; sleep 1; done
[[ $(ask "$page/api/v1/health") == 200 ]] || { echo "It does not start again." >&2; exit 1; }
sleep 3
for one in api worker; do
  [[ $(docker inspect --format '{{.RestartCount}}' "$(server ps --quiet $one)") == 0 ]] || { echo "The $one does not start with the new master key." >&2; exit 1; }
done
echo "The rehearsal went well."
