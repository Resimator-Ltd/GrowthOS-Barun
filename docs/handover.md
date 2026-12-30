# Handover: from design to build (26 December 2026)

Written by the session that made the design. The reader is a new Claude Code session, or the
owner, with none of that conversation.

## The verdict

**Ready to start phase 0. Not ready to build all 531 frames at once.**

The design is complete enough to build phases 0 to 4 without guessing what a screen shows.
How the system works behind the screens is proposed in `docs/architecture/`, and the owner
answered all seventeen questions about it on 26 December 2026
(`docs/decisions-to-confirm.md`). The first release is phases 0 to 4.

## Status

- DONE: the design. Two canvases, 531 frames, 64 journeys, exported to `design/`.
  Verified by: an automated check for contrast, wording and links that lead nowhere, run on
  every frame that changed in the last rounds and on all 35 frames of the second canvas.
  Twenty of those 35 were also looked at in the real canvas viewer. The other 15 (listings)
  were seen in a local render only.
- DONE: the new logo, the galaxy. Both canvases and the export use design system version
  `1798307564-7fa1`. All 531 frames were rendered again with it. Verified by: comparing old
  and new renders. The logo changed and the menu moved down by 2 px. The frame heights
  stayed the same, except the two design spec frames, which grew by 3 px. The second canvas
  was opened once in the real viewer after the change and loaded without an error.
- DONE: this package. Product rules R-01 to R-40, architecture decisions D1 to D12, data
  model, API conventions, integrations, testing, security, CI/CD, the roadmap, and
  decision-complete plans for phases 0 and 1.
  Verified by: a script that checks every rule, decision, question and frame named in these
  documents exists, and every file path resolves. Its result is in "Verification" below.
- NOT STARTED: all code. There is no `justfile` and no CI. Every command in the plans is
  created by phase 0.

## Decisions

Made by the owner during design (`docs/product/rules.md`, last section):

- Phone frames are dropped for now. The desktop product and its core come first.
- Trading shows real money as well as paper, with the limits in R-28.
- Each agent can have a model per kind of task, chosen by the owner or recommended. A task
  that is a decision can pair a language model with a decision model such as Jev (R-21).
- Model providers connect by key. A ChatGPT plan can be connected once OpenAI approves it.
- The R&D lab recommends new third-party services, with its reason shown. A new service
  starts as a 14-day trial after the owner's yes (R-27).
- Growth in each business is led by its manager.
- Every agent has a performance index with suggestions to improve it.
- Video limits are set by the owner and do not depend on other budgets (R-29).
- All 25 system additions are approved.

Answered by the owner on 26 December 2026 (`docs/decisions-to-confirm.md`):

| Question | Answer |
| --- | --- |
| The five assumptions | Confirmed |
| Q1 First release is phases 0 to 4 | Yes |
| Q2 One Rust program, one Postgres, our own agent loop (D1, D2, D9) | Yes |
| Q3 The owner's yes enforced by the compiler (D3) | Yes |
| Q4 Host | Not decided. The owner names it later. UpCloud or another. |
| Q5 Repository `growth-os` | Yes, and public for now |
| Q6 Model keys first, ChatGPT plan sign-in later | Yes |
| Q7 Mail service chosen at step 0.5 | Yes |
| Q8 Design system bundle as shipped (D6) | Yes, with the new galaxy logo |
| Q9 A trial message approved once goes to each new person (R-34) | Yes |
| Q10 Sign-in gives the same answer for every address (D10) | Yes, with two new lines of copy |
| Q11 Trading on paper first, real money last | Yes |
| Q12 Outside advice before the first real contact and before real-money trading | Yes |
| Q13 Map as a list first, the 3D city when the prototype source arrives | Yes |
| Q14 One owner, workspace id everywhere, private side apart (D7, D8) | Yes |
| Q15 English only, one word catalogue (D11) | Yes |
| Q16 Phone, referral offers, price tests, inviting people: left out | Yes |
| Q17 The owner arranges Jev access for a spike before phase 4 | Yes |

Still proposed, because they were not asked as questions: D4 (secrets are write-only), D5
(REST with a generated client) and D12 (test at the seams with a real database). They stand
unless the owner objects.

## What is not verified

Say these out loud before relying on them.

- **Nothing in `docs/architecture/` has been built or run.** It is a proposal the owner
  accepted on paper.
- **The design system bundle had not been loaded in a real app or a unit test** when this was
  written. It has since (see "Since this was written"). The bundle changed on 26 December (the logo), so the types
  in `components/index.d.ts` changed too: the logo's moves are now `open`, `expand` and
  `launch`.
- **The integrations.** What each service can do was recorded on 25 and 26 December from
  their public pages. Rows that say "not checked" were not checked. Re-check each one in the
  phase that builds it.
- **The first canvas was not opened in the real viewer after the logo change.** All 496 of
  its frames were rendered locally with the new bundle.
- **The example data is invented.**
- **Legal points** (personal data, unsolicited business email, trading with company money)
  were not assessed. The owner takes advice (Q12).

## Known gaps in the design

- The phone layout is not designed.
- The 3D city prototype is not in the export. The owner has it (Q13).
- Referral offers and price tests are not drawn.
- How agents build the software of a new business is not specified (phase 5).
- A few frames have a toast over table text. Listed in `design/README.md`.
- The frame `R8-SignIn-Wrong` still shows the old error wording. The app follows Q10.

## Since this was written

27 December 2026:

- The repository is `Resimator-Ltd/GrowthOS-Barun`, public. It keeps that name instead of
  `growth-os` (Q5).
- The phase 0 plan was checked and approved with changes: F1 to F7 in
  `docs/decisions-to-confirm.md`.
- Step 0.4 proved the design system bundle in the app, by day and by night (D6).
- A coordinator builds, has each pull request reviewed by a separate agent, and merges it
  without the owner. The rules are in `CLAUDE.md`.

## Blockers

- The first real model waits for "Add a model provider" (steps 2.8 and 3.4), where the owner chooses the provider, enters its key and sets its
  limit (F24), and for staging. The drawings of
  one industry and of the tab "Now" came on 30 December (F27), and steps 2.14 and 2.15 are built from them. The owner still confirms F12 to
  F16, F18, F22, F47 to F50, F60 and point 10 of F62 in `docs/decisions-to-confirm.md`.
- GitHub settings, needed before step 0.6. Only the owner can change them: protect `main` (a pull
  request is required, no approving review, see F6), and turn on secret scanning with push
  protection.
- A host for staging. Unblocked by: the owner naming it (Q4). Needed for step 0.8 only.

## Next action

This was written before anything was built. Since then phase 1 is finished, and of phase 0 only
staging is left (step 0.8). What comes next is in the progress table of
`plans/pending/phase-2-agents-and-work.md`. A new session reads `CLAUDE.md` and that plan first.
It does not ask the settled questions again.

## Verification

Filled in by the check that ran on 26 December 2026, before the package was put in the
repository:

```text
documents checked: 26
rules defined: 40, referenced: 34
decisions defined: 12, referenced: 12
questions defined: 17, referenced: 17
frames in index: 531, journeys: 64, screenshots present: 531, sources present: 531
project skills: 7
problems: 0
exit code: 0
```

What the check covers: every rule, decision and question named in these documents is defined,
every frame named in a plan or a skill is in `design/frames.csv`, every file path in backticks
exists (paths a step will create are skipped), every skill has a name that matches its folder
and is listed in `CLAUDE.md`, and every frame in the index has its screenshot and its source.

What it does not cover: whether the architecture is right. No secret scanner was installed in
the session that made this package. A pattern search for common key formats found none, and
a search for personal email addresses found only example ones. Run the real scan before the
first push, because the repository is public. Done on 27 December 2026: gitleaks over every
commit found nothing, after it was seen to report a planted fake key.

## Skills review

- Planning: the plans follow the phase, step, acceptance, verification, blocked-by shape, and
  every question for the owner was asked in one file with a recommendation and is answered.
  Phases 2 to 10 are named and not planned, on purpose.
- Test-first: the strategy is written and nothing is tested, because nothing exists. The first
  real proof is step 0.1 breaking a test on purpose.
- Security: the threat model and the trigger paths are written. A public repository adds
  rules for CI and for what may be committed. Two points need outside advice (Q12).
- Service architecture: one owner per table is stated and not yet enforced by a test. Step
  0.2 adds it.
