# Growth OS: how to work here

## The goal

Build Growth OS: a web app where one owner runs many small software businesses with AI agents
as employees. The owner must be able to answer three questions in the first minute of the day:
what needs me, what is going well and what is losing money, and what the agents are doing now.

The owner is a solo founder and the only user. He has used a tool that built and ran companies
with AI and disliked it, because agents said "done" without proof and acted without asking.
So this product is judged on two things above all: **nothing that matters happens without the
owner's yes**, and **nothing is called done without proof**. Hold your own work to the same two
standards.

## Sources of truth, in this order

1. `docs/product/rules.md`: product rules as testable statements. A rule beats a frame.
2. `design/`: the frames and their handoff notes. A frame beats your memory of the brief.
3. `docs/product/design-brief.md`: the brief the design was made from.
4. `docs/architecture/`: how the system is built. `decisions.md` records each choice and why.

### The live designs

`design/` is an export of these. They open only for the owner.

| Design | What it holds | Version |
| --- | --- | --- |
| [Growth OS design system](https://claude.ai/artifact/HnRa1KanGsdZUtJdzak5J9) | Components, tokens, fonts, the logo | `1798307564-7fa1` |
| [GrowthOS-platform](https://claude.ai/artifact/2iiwJmSD7G5CZUvNXFjmGg) | 505 frames, 59 journeys | `1798626207-55cb` |
| [GrowthOS-platform, part 2](https://claude.ai/artifact/BgwATda1GuyE9BbYb5thMa) | 35 frames, trials and listings | `1798625511-196d` |

Before a step that builds a screen, compare these versions with the live ones. If one has
changed, stop and ask the owner which to follow.

When two sources disagree, stop and write the conflict into `docs/decisions-to-confirm.md`.
Do not pick one silently.

## Boundaries

- **Never weaken the owner gate.** Every action that moves money, publishes, writes to a real
  person, trades, signs up, pays or accepts terms goes through `crates/gate`. There is no
  second path. Read the `growthos-owner-gate` skill before touching it.
- **Never put a secret anywhere it can be read.** No key, token or password in a response, a
  log, a test fixture, a commit or a prompt. Name the variable, never print the value.
- **Never build what the design does not show, except to close a small gap.** A missing state, such
  as an error, waiting or an empty list, is built from the components and words the design already
  has, and written into `docs/decisions-to-confirm.md` with a picture. It does not wait for a yes
  (F37). A missing screen, or anything that changes what the product does, is a question for the
  owner, not a guess.
- **Never invent copy.** Words come from the frames. New words follow `docs/product/rules.md`
  (R-37, R-38) and are listed in the pull request for the owner to read.
- **The phone layout, the 3D city and live trading are out of scope** until their phase says
  otherwise (`plans/roadmap.md`).
- **Ask before** adding a dependency, a menu item, a colour, a table owned by another module,
  an external service, or anything on the "Ask first" list in `docs/quality/security.md`.
- Describing a problem is not a request to change code. When the owner thinks out loud, the
  deliverable is an assessment. Change code when asked to, or when a plan step says so.

## How work is done

- **One plan step at a time**, from `plans/pending/`. Each step names its acceptance criteria,
  its verification command and what it is blocked by. Update the plan's progress table when a
  step lands.
- **Test first.** Write the failing test, watch it fail for the right reason, make it pass.
  A database change is proven against a real Postgres, never only against a mock.
  Details: `docs/quality/testing.md`.
- **Vertical slices.** One path from migration to API to screen, with its states, before the
  next. Not all tables, then all endpoints, then all screens.
- **Small pull requests** on a branch, never on `main`. Each one names the rules (R-ids) and
  the frames it implements.
- **Look things up.** Crate and package APIs change. Read the current documentation for the
  version in the lockfile before using an API you have not used in this repository.

## Work runs without the owner

Asked for by the owner on 27 December 2026. The main session is the coordinator. For each step
it does all of this without asking:

1. Build the step on its own branch, commit, push and open a pull request. Nothing is left only
   on this machine.
2. Give the pull request to a fresh reviewer agent that did not write it. The reviewer gets the
   step's acceptance criteria and the diff, not the coordinator's opinion.
3. Fix what the reviewer proves wrong, and answer what it does not.
4. Merge by squash when the step's verification command and `just check` exit 0, CI is green
   once it exists, and no important finding is open. Then start the next step.
5. Report what was merged, with the evidence.

The coordinator still stops for the owner when a step needs something only the owner can give or
decide:

- money, an account, terms, a real key, or a host
- a screen that the design does not have, or a gap with no sensible answer in the design (F37)
- a dependency, a service or a table outside the approved plan
- a change to a product rule or to the owner gate's policy
- the start of a new phase

The pull request shows the work. For a screen: the built screen beside its frame, in day and
night, with the link to the design. For anything else: what changed, and the output and exit code
of the checks.

Commits carry the owner's name as author, with GitHub's no-reply address, never a private one. No
AI attribution line in a commit or a pull request.

## Keep the context small

Find the frame in `design/frames.csv` with a search, then open only that frame's journey,
source and screenshot. Never read a whole canvas, `canvas.json` or all of `frames.csv`.

## Verify before you report

Before saying anything is done, check each claim against a tool result from this session.

- Say what you ran and what it printed. "Tests pass" needs the command and its exit code.
- Label anything you did not run as unverified. Name every step you skipped.
- Report a failure with its output. Do not retry quietly until it passes.
- The single command that must be green before a step is done: `just check`
  (it exists after phase 0, step 0.1).

## How to report

Outcome first, then the evidence, then risks, then the next step. Plain sentences. No working
labels, arrows or abbreviations the owner did not use. Keep it short.

## Skills

Project skills live in `.claude/skills/` and load by themselves when their description fits:

| Skill | Use it when |
| --- | --- |
| `growthos-frame-to-code` | turning a frame or a journey into a screen |
| `growthos-owner-gate` | anything that acts on the world, approvals, the inbox, undo, the stop button |
| `growthos-backend` | Rust, migrations, queries, endpoints |
| `growthos-frontend` | React screens, the design system, fixtures, states |
| `growthos-connector` | connecting or calling a third-party service, secrets, webhooks |
| `growthos-agent-runtime` | agents, tasks, models, proof, the decision model |
| `growthos-done` | before calling a step, a pull request or a phase done |

The owner's own skills are also installed. Use them where they fit, and prefer a project skill
when both apply:

| Work | Skill |
| --- | --- |
| Planning a phase, front-loading questions | `zizi-skills:planning` |
| Test-first work, mutation checks | `zizi-skills:tdd-skill` |
| Service boundaries, table ownership | `zizi-skills:service-architecture` |
| Security review, secrets, dependency intake | `zizi-skills:security-and-hardening`, `claude-security:claude-security` |
| Queries, indexes, schema | `zizi-skills:database-optimization` |
| Frontend structure | `zizi-skills:frontend` |
| Third-party APIs, webhooks, OAuth | `zizi-skills:integrations` |
| Branches, commits, end-of-work sweep | `zizi-skills:git-sync` |
| Reviewing a diff | `zizi-skills:code-quality`, `pr-review-toolkit:review-pr` |
| Docs before code | `zizi-skills:source-driven-development` |
| A failing test or build | `zizi-skills:debugging-and-error-recovery` |
| Pausing or ending a session | `zizi-skills:handoff` |

If a named skill is not installed in the session, carry on without it and say so.
