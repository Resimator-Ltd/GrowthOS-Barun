# Roadmap

The design has 540 frames in 64 journeys. They are not built at once. Each phase is a set of
vertical slices that ends with something the owner can use and judge.

Phase 1 is finished (`plans/archive/`), and of phase 0 only staging is left (`plans/pending/`).
Phase 2 is being built, and phase 3 has a draft that waits for the owner's answers. Every later phase gets
its plan at its own start, with its own question round, because what is learned in the phase
before changes it. A phase is not started until the one before it is done and its plan is
approved, except as the owner said on 28 December 2026 (see "Rules for every phase").

## Order and reasons

| Phase | Builds | Design it covers | Ends when |
| --- | --- | --- | --- |
| 0 Foundation | Repository, checks, database, API contract, design system in the app, sign-in, shell, CI | Round 8: sign in, the frame | The owner signs in on staging and sees the empty shell. `just check` is green in CI. |
| 1 The owner's yes | The gate, questions, inbox, undo, expiry, the emergency stop, the audit log | Round 1: inbox, one question. Round 8: the stop. | A scripted agent proposes an action, the owner answers in the inbox, a fake service receives exactly what was approved, and the proof is in the log. |
| 2 Agents and work | Businesses, teams, agents, tasks with proof, the model router, ask an agent, memory, Overview with real data, keep or drop | Rounds 1, 2, 3 (ask), 7 (chart, models, memory) | A real agent on a real model does a read-only task for one business and shows proof. |
| 3 Access | The secret vault, connections, providers and limits, new services, costs | Round 7: costs and access, new services | A key is added, tested, used by one agent, and never shown again. |
| 4 Growth core for one business | Plan, evidence, contacts, messages, content, results, with one sending service | Round 5: this week, plan, contacts, messages, content, results | One real message goes to one real person after the owner's yes, and "do not contact" holds. |
| 5 Idea to business | Idea factory, validation, build, store checklist, R&D lab | Round 4 | Starts with research: what builds the software of a new business is not specified. |
| 6 Money | Finances, budgets, payments read from Stripe, trading on paper, then real money last | Round 6 | Paper trading has run for a period the owner sets before real money is discussed. |
| 7 Growth breadth | Social, ads, outreach, YouTube, signals, growth lab, communities, articles, search and AI, fit, trials, listings | Round 5 and the second canvas | One integration at a time, each with a spike first. |
| 8 Talk and calls | Video call with one agent, the morning call, calendar | Round 3 | Needs a choice of voice and video service. |
| 9 The private side | News, mail, content studio, video, channels | Round 9 | Built in its own schema from its first table. |
| 10 Phone | The phone layout | Not designed | Needs design first. |

Why this order: phase 1 is the product's promise, so it is proven before any agent can act.
Phases 2 and 3 make agents real and safe. Phase 4 is the first time the system touches a real
person, on the narrowest path. Money that can be lost comes after everything that guards it.

## Rules for every phase

- A phase starts with its plan: steps with acceptance criteria and a verification command,
  the frames each step builds, a question round with recommendations, and the owner's
  approval. Use `zizi-skills:planning`. On 28 December 2026 the owner said to continue the
  phases without stopping. Phase 1 starts after step 0.7, and staging follows when a host is
  named (F11).
- A phase that connects a third-party service starts with a spike against the real service,
  and updates `docs/architecture/integrations.md` with what was found and the date. The exception for
  model providers is in F24.
- A phase ends with: every frame in its scope built or listed as deferred with a reason, every
  rule it touches tested, the journey test green, and a short record moved to `plans/archive/`.
- Frames from a later phase are never built early because they are nearby.

## Not on the roadmap

- Referral offers and price tests: discussed, not designed.
- The 3D city: the map's list view is built in phase 2. The city itself waits for the owner's
  prototype source (Q13).
- Inviting other people: the data model allows it (D7). No screen is designed for it.

## Progress

| Phase | Status | Plan | Record |
| --- | --- | --- | --- |
| 0 Foundation | In progress | `plans/pending/phase-0-foundation.md` | |
| 1 The owner's yes | Finished, 28 December 2026 | `plans/archive/phase-1-owner-gate.md` | The same file |
| 2 Agents and work | In progress. The first real model waits for steps 2.8 and 3.4, staging, and a key that the owner enters | `plans/pending/phase-2-agents-and-work.md` | |
| 3 Access | In progress. Steps 3.1 to 3.3 are merged, 3.4 comes after 2.8 | `plans/pending/phase-3-access.md` | |
| 4 to 10 | Not planned | | |
