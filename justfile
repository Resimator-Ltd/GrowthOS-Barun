set shell := ["bash", "-euo", "pipefail", "-c"]
set positional-arguments

# List the commands
default:
    @just --list --unsorted

# The checks to run before every push. CI also runs types, e2e, deps and secrets.
check: backend frontend contract rules

# Format, lint and tests of the Rust code
backend: postgres
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --locked

# Format, lint, tests and the production build of the web page
frontend: install check-design-system
    cd frontend && pnpm format:check
    cd frontend && pnpm lint
    cd frontend && pnpm test
    cd frontend && pnpm build
    scripts/check-page.sh

# What must not compile does not, and the released program holds nothing made for tests
types: install
    scripts/test-one.sh does_not_compile
    scripts/check-release.sh

# Check that the client in the app was made from the api as it is now
contract: install
    scripts/contract.sh check

# Make the client again after the api changed
client: install
    scripts/contract.sh write

# List the product rules of the finished phases that have no test
rules: install
    scripts/rules.sh

# The journeys in a browser, against everything running. Give a name to run one of them
e2e *name: install
    cargo build --locked
    cargo build --locked --package growthos-connect --example scripted_agent
    cd frontend && pnpm exec playwright test "$@"

# Build the images and rehearse a whole server with them, on Linux. Add `browser` for the journeys too
rehearse *with: install
    scripts/rehearse.sh "$@"

# Look from the outside whether a server answers as it should
smoke address:
    scripts/smoke.sh "$1"

# Known faults and licences of the packages we use
deps: install
    cargo deny --locked check
    cd frontend && pnpm audit --audit-level high

# Look for secrets in everything that was ever committed
secrets:
    scripts/secrets.sh

# Install the frontend packages exactly as locked
install:
    cd frontend && pnpm install --frozen-lockfile

# Format both sides
format:
    cargo fmt --all
    cd frontend && pnpm format

# Check that the design system in the app is the one in design/, unchanged
check-design-system:
    scripts/check-design-system.sh

# Start Postgres on this machine, if it is not running
postgres:
    scripts/postgres.sh

# All tests, without format and lint
test: postgres install
    cargo test --workspace --locked
    cd frontend && pnpm test

# The tests of one crate or one test file, or those whose name contains the text
test-one name: postgres
    scripts/test-one.sh "$1"

# The whole stack on this machine
dev: install
    scripts/dev.sh
