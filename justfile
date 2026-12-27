set shell := ["bash", "-euo", "pipefail", "-c"]
set positional-arguments

# List the commands
default:
    @just --list --unsorted

# Everything a pull request needs: format, lint and all tests
check: install check-format lint test

# Install the frontend packages exactly as locked
install:
    cd frontend && pnpm install --frozen-lockfile

# Check the format of both sides, changing nothing
check-format:
    cargo fmt --all --check
    cd frontend && pnpm format:check

# Format both sides
format:
    cargo fmt --all
    cd frontend && pnpm format

# Lint both sides, with warnings as errors
lint:
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cd frontend && pnpm lint

# All tests
test:
    cargo test --workspace --locked
    cd frontend && pnpm test

# The tests of one crate or one test file, or those whose name contains the text
test-one name:
    scripts/test-one.sh "$1"

# The whole stack on this machine
dev: install
    scripts/dev.sh
