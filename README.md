# Growth OS

One owner runs many small software businesses with a team of AI agents. The owner sees what
every agent is doing, answers the few questions that need a human, and steps in anywhere.

This repository starts as a handover from design to build. Nothing is built yet.

## Start here

1. `docs/handover.md`: what is finished, what is decided, what is open, and the first action.
2. `docs/decisions-to-confirm.md`: the owner's answers to seventeen questions. All answered.
3. `CLAUDE.md`: how an agent works in this repository.
4. `plans/roadmap.md`, then `plans/pending/phase-0-foundation.md`.

## What is where

| Path | What it holds |
| --- | --- |
| `docs/product/` | The design brief, the product rules as testable statements, the glossary |
| `docs/architecture/` | System overview, decisions, data model, API conventions, integrations |
| `docs/quality/` | Test strategy, threat model and security controls, CI/CD |
| `plans/` | Roadmap and the decision-complete plans for the first two phases |
| `design/` | The export of both design canvases: 531 frames, 64 journeys, the design system |
| `.claude/skills/` | Project skills for Claude Code |

## This repository is public

Anyone can read everything committed here. Never commit a secret, real customer data or real
money figures. The rules are in `docs/quality/security.md` and `docs/quality/ci-cd.md`.
No licence file is included, so all rights stay with the owner.

## Stack

Rust backend (axum, tokio, sqlx), Postgres, React 18 with TypeScript. Test-first. See
`docs/architecture/decisions.md` for each choice and its reason.

This handover comes as two archives because of the size of the pictures. Both unpack into one
`growth-os` folder: the second adds `design/`. The folder `.claude/` is hidden on a Mac: press
Cmd, Shift and the full stop key in Finder to see it.
