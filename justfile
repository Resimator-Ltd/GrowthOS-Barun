set shell := ["bash", "-euo", "pipefail", "-c"]
set positional-arguments

# List the commands
default:
    @just --list --unsorted

# Everything a pull request needs: format, lint and all tests
check: install check-format check-design-system lint contract test

# Install the frontend packages exactly as locked
install:
    cd frontend && pnpm install --frozen-lockfile

# Check the format of both sides, changing nothing
check-format:
    cargo fmt --all --check
    cd frontend && pnpm format:check

# Check that the design system in the app is the one in design/, unchanged
check-design-system:
    scripts/check-design-system.sh

# Format both sides
format:
    cargo fmt --all
    cd frontend && pnpm format

# Lint both sides, with warnings as errors
lint:
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cd frontend && pnpm lint

# Check that the client in the app was made from the api as it is now
contract:
    scripts/contract.sh check

# Make the client again after the api changed
client:
    scripts/contract.sh write

# Start Postgres on this machine, if it is not running
postgres:
    scripts/postgres.sh

# All tests
test: postgres
    cargo test --workspace --locked
    cd frontend && pnpm test

# The tests of one crate or one test file, or those whose name contains the text
test-one name: postgres
    scripts/test-one.sh "$1"

# The whole stack on this machine
dev: install
    scripts/dev.sh
