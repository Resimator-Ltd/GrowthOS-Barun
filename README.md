# Growth OS

Growth OS is a web app where one owner runs many small software businesses with a team of AI
agents. The agents do the work. The owner sees what every agent is doing, answers the few
questions that need a human, and can step in anywhere.

Two promises shape everything in it:

- **Nothing that matters happens without the owner's yes.** An agent can propose to spend,
  send, publish or trade. It cannot do it alone.
- **Nothing is called done without proof.** A finished task shows a link, a number or a picture.

![The design of one question: an agent asks to raise an ad budget, with the reason, the cost and what happens with no answer](design/screenshots/part1/R1-Question.jpg)

*A design, not a working screen. The names and numbers are invented.*

## Where it stands

**The design is finished. The app has sign-in, the menu, the inbox, questions,
the settings and the emergency stop. No real agent works in it yet.** The first release is phases 0 to 4.

| Phase | What it gives | Status |
| --- | --- | --- |
| 0 Foundation | Sign-in, the menu, the database and automatic checks | Built, except staging |
| 1 The owner's yes | Questions, the inbox, undo and the emergency stop | Built, with a scripted agent |
| 2 Agents and work | Real agents that do tasks and show proof | Next. The plan is a draft |
| 3 Access | Safe storage for keys, limits and costs | On the roadmap |
| 4 Growth for one business | The first real message to a real person, after a yes | On the roadmap |

Later phases and their order are in the [roadmap](plans/roadmap.md).

## Find your way

| To see | Go to |
| --- | --- |
| What is decided and what comes next | [docs/handover.md](docs/handover.md) |
| The owner's answers to every question so far | [docs/decisions-to-confirm.md](docs/decisions-to-confirm.md) |
| What the product must always do | [docs/product/rules.md](docs/product/rules.md) |
| How the system is put together | [docs/architecture/overview.md](docs/architecture/overview.md) |
| Security, testing and CI | [docs/quality/](docs/quality/) |
| The plan that comes next | [plans/pending/phase-2-agents-and-work.md](plans/pending/phase-2-agents-and-work.md) |
| Every screen, with its words and states | [design/README.md](design/README.md) |
| How Claude Code works in this repository | [CLAUDE.md](CLAUDE.md) |

## Built with

A Rust backend (axum, tokio, sqlx), Postgres, and React 18 with TypeScript. Tests are written
first. The reason for each choice is in [decisions.md](docs/architecture/decisions.md).

## Run it

You need [Rust](https://rustup.rs), Node 22.22.2 or newer, [pnpm](https://pnpm.io) 10,
[just](https://just.systems) and Docker.

```bash
just dev
```

This starts Postgres, the api, the worker and the web page at http://localhost:24680. Sign in there as
`owner@example.com`: every mail that the program sends on this machine is at http://localhost:24684.
After that you see Overview, the inbox with example questions, and the settings. The other pages say
that they are not built yet.

Ctrl-C stops the program and the page. Postgres and the mail catcher keep running until
`docker compose down`. Four components of the design system are at
http://localhost:24680/design-system.html, a page for developers only.

```bash
just check
```

This runs everything a pull request must pass: format, lint and all tests. `just` alone lists the
other commands. How it runs on a server is in [docs/runbook.md](docs/runbook.md). The tests start the Postgres they need with Docker.

## This repository is public

Never commit a secret, real customer data or real money figures. The rules are in
[security.md](docs/quality/security.md) and [ci-cd.md](docs/quality/ci-cd.md).

## Licence

There is no licence file, so all rights stay with the owner. Parts made by others keep their
own licences, listed in [design/THIRD-PARTY.md](design/THIRD-PARTY.md).
