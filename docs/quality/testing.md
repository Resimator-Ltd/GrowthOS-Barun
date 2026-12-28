# Testing

The rule: a change is not done until a test exercises it, and you have watched that test fail
for the right reason first. Code that compiles is not proof.

## Why the tests are shaped this way

The risk in Growth OS is not a wrong sum inside one function. It is an agent doing something
the owner did not approve, a number shown without its age, or a secret in a log. Those live at
the borders: between our code and the database, a model, a third-party service, the browser.
So most of the effort goes there.

## The layers

| Layer | What it proves | Tools | Runs |
| --- | --- | --- | --- |
| Rules | The gate policy, money, limits, windows and wording rules, as pure functions | Rust unit tests, table-driven. Property tests for the gate. | Every push |
| Types | A side effect cannot be written without an approval (R-04) | Compile-fail tests | Every push |
| Database | Queries, constraints and migrations against a real Postgres | One fresh database per test | Every push |
| HTTP | Each endpoint: signed out is refused, the owner gets the right shape, errors are plain | The real app booted in the test, the real database | Every push |
| Contract | The TypeScript client matches the server | Regenerate and compare | Every push |
| Screens | Each state of each screen, with the frame's example data | Vitest, Testing Library, a mock server fed from the generated types | Every push |
| Words | No banned word, no exclamation mark, no vague button (R-37, R-38) | A test over the message catalogue | Every push |
| Journeys | The five journeys in the brief, end to end, in a browser | Playwright against the whole stack | Every pull request |
| Accessibility | Contrast, names, keyboard reach (R-39) | An automated check inside the journey tests | Every pull request |
| Connectors | Our adapter against recorded real responses | Recorded fixtures with the date they were recorded | Every push |
| Live checks | A connector against the service's own sandbox | A scheduled job with sandbox credentials | Nightly, never on a pull request |

## Rules that this project adds

1. **Every product rule has a test with its id in the name.** `r09_stop_refuses_every_action`.
   `just rules` lists rule ids from `docs/product/rules.md` that have no test.
2. **A screen state is a test.** A journey note ends with "States: Default, Empty, Loading,
   Error…". Each one is a test that renders the screen with the fixture for that state. The
   fixture is built from the same example data as the frame, so the picture and the test agree.
3. **Database tests use a database.** A query proven only against a mock is not proven.
4. **Fixtures are honest.** A fixture for a third-party response is a recording of the real
   response, with secrets removed, never typed by hand from the documentation.
5. **The clock is injected.** Undo windows, expiry, trials and "today" are tested by moving a
   fake clock. No test contains today's date.
6. **The model is scripted.** Agent runs are tested with a provider that answers from a script.
   A test never calls a paid model.
7. **Prove a test can fail.** For anything on a trigger path (see `security.md`), break the
   code on purpose and watch the test go red, then restore it. A guard nobody has tried to
   remove is a guess.
8. **Two tests for every guard:** the wrong caller is refused, and the right caller gets
   through.
9. **Believe the exit code.** Capture the output and the exit code of the same run. Never read
   success from a summary line or through a pipe.

## What gets one end-to-end test

The five journeys from the brief, each added in the phase that completes it:

| Journey | Phase |
| --- | --- |
| A question: an agent asks, the owner sees why and the cost, answers, and may undo | 1 |
| Morning: Overview, decisions, inbox empty | 2 |
| Step in: map, business, agent, ask, set a new focus | 2 |
| Idea to business | 5 |
| Keep or drop | 2 |

Plus one for every flow that moves money, when its phase ships it.

## Commands

Phase 0 creates these. Until then they do not exist.

| Command | Does |
| --- | --- |
| `just check` | Everything a pull request needs: format, lint, all tests, the contract check |
| `just test` | All tests, starting Postgres if needed |
| `just test-one <name>` | One test by name |
| `just rules` | Product rules without a test |
| `just e2e` | The journey tests in a browser |
| `just dev` | The whole stack on this machine |

## What a report of "tests pass" must contain

The command, its exit code, how many tests ran, and anything skipped. A skipped test is an
unverified test: say why it is skipped or remove the skip.
