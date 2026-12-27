---
name: growthos-backend
description: Rust backend work in Growth OS. Use when adding or changing a crate, a migration, a query, an endpoint, a background job or an event, or when deciding which module owns a table or where logic lives. For actions on the outside world also read growthos-owner-gate.
---

# Backend

## Goal

A small Rust program that is boring to operate and hard to misuse: one binary, one Postgres,
clear module borders, and a contract the browser cannot drift from.

## What is already decided

Read `docs/architecture/decisions.md` before proposing a different shape. In short:

- A modular monolith. Crates: `domain` (pure rules), `store`, `gate`, `runtime`, `connect`,
  `api`. One binary with `api` and `worker` modes (D1).
- Postgres is the store, the job queue and the event log (D2).
- One module owns each table and is the only writer. Others call its functions.
- JSON under `/api/v1`, OpenAPI generated from the Rust types, TypeScript client generated
  from that and committed (D5). Conventions: `docs/architecture/api.md`.
- Tables and conventions: `docs/architecture/data-model.md`.

## Boundaries

- Pure rules go in `domain`, with no input or output, so they are tested without a database.
- Every table has `workspace_id` and every query takes it (D7).
- Money is whole cents and a currency. Never a float (R-25).
- Time is UTC in the database. Use the injected clock, never the system clock directly.
- Every number read from a tool is stored with its source and the time it was fetched (R-17).
- A route without a guard must not compile into the router. Deny by default.
- Errors leave the server as `problem+json` with a plain `title` and `action`. No stack
  trace, no internal id, no secret.
- Migrations only go forward. A breaking change is split: add, move data, switch, remove.
- Nothing from the `private` schema is read by business code (R-12, D8).
- Ask before adding a crate, a table in another module's area, or an endpoint the handoff
  notes do not describe.
- Look up the crate's current documentation for the version in `Cargo.lock` before using an
  API you have not used here. Do not write from memory.

## One slice

1. Find the endpoint and its shape in the journey's handoff notes.
2. Write the failing test at the highest seam that proves it: usually HTTP against the booted
   app with a real Postgres.
3. Migration, then the owning module's function, then the route.
4. Regenerate the OpenAPI document and the client.
5. Add the two guard tests: signed out is refused, the owner gets the shape.

## Verify

- `just check` exits 0. Report the command and the exit code, not a summary line.
- Database behaviour was run against a real Postgres, not a mock.
- `just contract` shows no drift.
- For a rule from `docs/product/rules.md`, the test name carries its id.
- A new query on a table that can grow has its plan looked at. Say what you saw.
