# Phase 1: The owner's yes

Status: finished on 28 December 2026. Every step is merged, every rule named below has a test, and
the journey test passes on GitHub. What was left out is under "Deferred". It rests on the working
choices F12 to F18, F22, F23 and F47 in `docs/decisions-to-confirm.md` that the owner has not
confirmed, and is corrected if one changes. It has only run on one machine and on GitHub, because there
is no staging yet (step 0.8).

Goal: prove the product's promise before any real agent exists. A scripted agent proposes an
action. The owner sees why, the cost and what happens with no answer, and answers. A fake
service receives exactly what was approved, once. Every step is in the log. The owner can
undo, and can stop everything.

Rules proven in this phase: R-01, R-02, R-04, R-05, R-06, R-07, R-08 (the 10 minutes), R-09, R-35,
R-38.

## Always / Never

- Always: a rule's test carries its id in the name.
- Always: after a guard is green, remove the guard, watch its test go red, and put it back.
- Never: a second way to run a side effect. No "internal" or "admin" bypass.
- Never: a real model or a real third-party service in this phase.
- Never: the "Ask back" flow. It needs a model and belongs to phase 2.

## Steps

### Step 1.0: Businesses, teams and agents as records (Size: S)

- Acceptance criteria:
  - `industries`, `businesses`, `teams` and `agents` exist as in `docs/architecture/data-model.md`,
    owned by `runtime`. A question names an agent and a business, and the stop starts one team.
  - They hold data only. Nothing runs, and no screen creates or changes one before phase 2.
  - The example data fills them, in local and staging only.
- Verification command: `just test-one runtime_records`
- Files likely touched: `crates/runtime/src/*`, `migrations/*`, `seed/*`.
- Test seams: the runtime's public functions against a real Postgres.
- Blocked by: phase 0 up to step 0.7.

### Step 1.1: The gate policy as a pure function (Size: S)

- Acceptance criteria:
  - `decide(policy, action)` returns Run, Ask or Refuse for every action class and permission
    level. Money, publishing, a message to a real person, a live trade, signing up or paying,
    and accepting terms return Ask at every level (R-01, R-03).
  - "Always do this" is refused for those classes, with one exception (R-05, F9): moving money
    inside an approved budget, up to the amount shown for the whole month. One cent over it asks.
    Raising a budget and paying someone new always ask.
  - A property test: without a rule that matches this exception, no input makes those classes
    return Run.
- Verification command: `just test-one gate_policy`
- Files likely touched: `crates/domain/src/gate/*`.
- Test seams: the function.
- Blocked by: phase 0 up to step 0.7.

### Step 1.2: Approvals as types (Size: S, decision D3)

- Acceptance criteria:
  - `Approved<A>` can only be constructed inside `crates/gate`.
  - A compile-fail test: a connector method called without one does not compile. A second:
    code outside `gate` cannot construct one.
  - The test-only constructor sits behind a feature, and a CI job proves the release binary
    is built without it.
- Verification command: `just test-one gate_types`
- Files likely touched: `crates/gate/src/approved.rs`, `crates/gate/tests/compile-fail/*`.
- Test seams: the compiler.
- Blocked by: 1.1.
- Trigger path: second review.

### Step 1.3: Questions, approvals and the log in the database (Size: M)

- Acceptance criteria:
  - Proposing an action that needs the owner creates a question with every field of R-06. A
    question without one of them cannot be stored. "No deadline" is a value, not a gap (F14).
    What happens with no answer can never be an action that needs the owner's yes.
  - Answering yes creates an approval bound to the hash of what was shown. A changed payload
    does not match and needs a new question.
  - An action is stored with its cost, and an ordinary one that costs money asks (R-01). What rules
    moved this month is counted for the whole budget, over all agents and rules, also those taken
    back (found in the review of step 1.1).
  - The audit log accepts inserts only. An update or a delete fails in the database.
- Verification command: `just test-one gate_store`
- Files likely touched: `crates/gate/src/*`, `migrations/*`.
- Test seams: the gate's public functions against a real Postgres.
- Blocked by: 1.0, 1.2.

### Step 1.4: Undo, expiry and running once (Size: M)

- Acceptance criteria:
  - An answer can be undone for 10 minutes and not after (R-08). An action that already ran
    and cannot be reversed says so instead of pretending. An action that cannot be reversed
    waits until the 10 minutes are over. Undoing one that ran reverses it, once, through the gate:
    the undo is the approval, and it covers only that reversal (F12, R-04).
  - At `expiresAt` the question does what its "with no answer" line said, and says so (R-07). A
    question with no deadline never does.
  - A worker runs an approved action through a fake connector exactly once, even when the
    job is delivered twice. A yes lasts 24 hours, or 24 hours after
    the start time the question named, and is then asked again. An action due in three days runs
    in three days (F13).
- Verification command: `just test-one gate_time` with the clock moved in the test.
- Files likely touched: `crates/gate/src/*`, `crates/store/src/jobs.rs`,
  `crates/connect/src/fake.rs`.
- Test seams: the gate and the job queue, with an injected clock.
- Blocked by: 1.3.

### Step 1.5: The emergency stop on the server (Size: S)

- Acceptance criteria:
  - After `POST /stop-all {confirm: true}` every approved action is refused, and every one
    that an agent proposes from then on. An open question waits (F15), and
    a running job stops at its next step (R-09). The stop does not depend on the page. Jobs
    that only read stop too. There are none yet. Step 2.2 builds that part.
  - While stopped, a question past its deadline stays open and nothing runs. An approved action
    that was refused is asked again after its team starts. Undo still
    takes an answer back. Reversing something that already ran waits for its team too (F15).
  - `POST /teams/:id/start` starts one team. Nothing else starts with it. The action
    carries its `team_id`, so the gate does not read the runtime's tables.
- Verification command: `just test-one r09`
- Files likely touched: `crates/gate/src/stop.rs`, `crates/api/src/stop.rs`.
- Test seams: HTTP and the worker.
- Blocked by: 1.4.
- Trigger path: second review.

### Step 1.6: The questions API and live events (Size: M)

- Acceptance criteria:
  - The `/questions` endpoints of `docs/architecture/api.md`, except `ask`, and `GET /events`,
    with the shapes of the handoff notes. The list is ordered by `expiresAt`, then `askedAt`,
    with "No deadline" first, as in `R1-Inbox`.
  - Each endpoint: signed out gets 401, the owner gets the shape. The client is regenerated.
  - `question.created` and `question.answered` reach an open event stream.
- Verification command: `just test-one questions_api` and `just contract`
- Files likely touched: `crates/api/src/questions/*`, `frontend/src/api/*`.
- Test seams: HTTP against the booted app.
- Blocked by: 1.4.

### Step 1.7: The inbox (Size: M)

- Frames: `R1-Inbox`, `R1-Inbox-Answered`, `R1-Inbox-Kept`, `R1-Inbox-AnsweredPrice`,
  `R1-Inbox-Filtered`, `R1-Inbox-Expired`, `R1-Inbox-Empty`, `R1-Inbox-Loading`,
  `R1-Inbox-Error`.
- Acceptance criteria:
  - Each frame above is a test with the frame's example data, and the screen matches it.
  - Answering is optimistic. On failure the row comes back with the error from the frame.
    No screen promises to send an answer later (F21).
  - "Answered today" shows Undo only inside the 10 minutes (F22).
  - Keyboard: Tab reaches a question, Enter on the pink button answers. One brand button per
    view (R-35).
- Verification command: `just test-one inbox`
- Files likely touched: `frontend/src/routes/inbox/*`, `frontend/src/additions/QuestionRow.tsx`.
- Test seams: the rendered route with a mock server typed from the contract.
- Blocked by: 1.6.

### Step 1.8: One question (Size: M)

- Frames: `R1-Question`, `R1-Question-Answered`, `R1-Question-Kept`, `R1-Question-Undone`,
  `R1-Question-Failed`, `R1-Question-Next`.
- Acceptance criteria:
  - Each frame is a test. Why, cost, "with no answer" and "answer by" are always shown.
  - "Always do this" appears only when the server offers it. Until the Memory screen is built in
    phase 2, the server offers it with example data only (F23).
  - "Ask Clara" and "Ask before you answer" are left out until phase 2 (F16). The line
    under "You said yes" follows F17.
  - Undo works from the page and from the toast, and stops working after the window.
- Verification command: `just test-one question`
- Files likely touched: `frontend/src/routes/inbox/question/*`.
- Test seams: the rendered route.
- Blocked by: 1.6.

### Step 1.9: Settings and the stop button (Size: M)

- Frames: `R8-Settings`, `R8-Stop-Confirm`, `R8-Stopping`, `R8-Stopped`, `R8-Stop-Offline`.
- Acceptance criteria:
  - The look and the language change at once, with no Save button, as the handoff note says.
    Alerts, the morning call and live trading are left out until they work (F16).
  - The owner can sign out. The line about Ctrl K is hidden until the command menu exists (F21).
  - The stop dialog offers a "keep" button (R-38). The danger button is never the default.
  - With the connection lost while stopping, the screen says so and the server is still
    stopped.
  - A start says which stop it lifts, by its `stoppedAt`. One that reaches the server late then
    cannot lift a stop that was pressed after it. Found in the review of step 1.5.
- Verification command: `just test-one settings`
- Files likely touched: `frontend/src/routes/settings/*`, `crates/api/src/settings.rs`.
- Test seams: the rendered route, HTTP.
- Blocked by: 1.5, 1.6.

### Step 1.10: Overview, first slice (Size: S)

- Frames: `R1-Overview-FirstDay`, `R1-Overview-Clear`, `R1-Overview-Loading`,
  `R1-Overview-Offline`.
- Acceptance criteria:
  - "Waiting for you" shows the open questions from real data. The menu shows their count.
  - Every other section is in its first-day state from the frame. Nothing is invented.
  - One brand button (R-35). The frame shows two: see F7.
  - The "Connection lost" banner leaves out the sentence about answers (F21).
- Verification command: `just test-one overview`
- Files likely touched: `frontend/src/routes/overview/*`, `crates/api/src/overview.rs`.
- Test seams: the rendered route.
- Blocked by: 1.7.

### Step 1.11: The journey, end to end (Size: S)

- Acceptance criteria:
  - One browser test: sign in, a scripted agent proposes a payment, the question appears
    without a reload, open it, answer yes, undo is offered and the fake service has no call yet.
    With the clock moved past the 10 minutes it has exactly one call with the approved payload,
    and the log has every step. Then stop everything and show
    that the next proposal is refused.
  - `growthos worker` runs the queue of the gate. Until then nothing in the program carries out a yes or
    ends a question whose time is over, and the inbox shows the words of a yes as if it had been done.
    Found in the review of step 1.6. The released program has no service yet, so there
    whatever is approved is given up, and the inbox says that it did not happen. The journey above
    has a fake service.
  - The accessibility check passes on every screen of the journey.
- Verification command: `just e2e question`
- Files likely touched: `e2e/question.spec.ts`, `src/main.rs`.
- Test seams: the whole stack in a browser.
- Blocked by: 1.8, 1.9, 1.10.

## Deferred, with the reason

| Frames | To | Why |
| --- | --- | --- |
| `R1-Question-AskBack` | Phase 2 | Needs a model. |
| Passkeys | When the host is chosen and the screen is drawn | F18. |
| `R1-Inbox-Service` | Phase 3 | Needs new services. |
| `R8-Settings-Live`, `R8-Settings-Live-Confirm` | Phase 6 | Live trading. |
| `R8-Command` | Phase 2 | Calls an agent. |
| What was done with no answer, in the text of a question that ran out while something was left of an earlier yes (R-07) | Phase 2 | Until real agents ask, no question has both. The log has it. Found in the review of step 1.6. |
| Alerts to a phone, in `R8-Settings` | No phase yet. To place when phase 3 is planned | F16. They need a service that sends them. |
| The morning call, in `R8-Settings` | Phase 8 | F16. |
| The line about Ctrl K, in `R8-Settings` | Phase 2, step 2.20 | F21. |
| "Ask Clara" and "Ask before you answer", in `R1-Question` | Phase 2, step 2.11 | F16. They need a model. |
| "See the task" on a question that ran out | Phase 2, with the task page | F39. There are no tasks yet. |
| The chart in the proof, and "See the 6 customers" | When something real gives those figures | F40. |
| Undo for 7 days of a dropped business and a deleted memory (R-08) | Memory in phase 2, step 2.12. A dropped business with keep or drop (F28) | Neither exists yet. |
| The other Overview frames | Phase 2 | Need businesses, money and agents. |

## Decision log

| Decision | Chosen option | Why |
| --- | --- | --- |
| A scripted agent, not a real one | Yes | The gate must be proven without a model's unpredictability. |
| Undo of an action that already ran | Reverse it if it can be reversed. Otherwise say it cannot be undone | The brief asks for honesty over comfort (R-16). |
| Jobs that only read during a stop | They stop too | `R8-Stop-Confirm` says it stops "All work". |
| Order of questions with no deadline | First, oldest first | `R1-Inbox` shows them so. |
| "Always do this" before Memory exists | Only with example data (working choice, F23) | The frame says a rule is changed in Memory, which is built in phase 2. |
| Changing a secret and destructive actions | Always ask, at every permission level (step 1.1) | The glossary names both classes and no rule says how far an agent may go. The stricter reading, until the owner says otherwise. |
| An ordinary action at the level Suggest | Asks, as at the level Ask (step 1.1) | "It can only propose", and a proposal to the owner is a question. |
| An "Always do this" for money, at every permission level | Covers it (step 1.1) | R-01 names the rule as the one exception "whatever the agent's permission level". |
| Where the class and the cost of an action come from | From its type in the program (step 1.3) | An agent that names them itself could call a payment ordinary. |
| What an ordinary action that costs money does | Asks, also when an "Always do this" covers its kind (step 1.3) | R-01, and R-05 lets a rule cover money only inside a budget. |
| "A month" in "up to €150 a month" | The last 32 days, for the whole budget (step 1.3) | It keeps the promise in every calendar month and time zone, also in one with an extra hour when summer time ends. It may ask a little sooner than needed. |
| What may happen with no answer | Nothing, or what the agent may do by its permission level alone (step 1.3) | Silence is never a yes. |
| An action that was started when its worker went away, or whose service gave no clear answer | It is `lost`: nobody knows whether it was done, so it never starts again by itself (step 1.4) | Trying again could pay twice. |
| An undo after the action ran | The question is open at once. A new yes waits until the first run is really taken back, and does not run if that failed. An undo of that yes, or of a no, then says that it is still there (step 1.4) | `R1-Question-Undone` shows the question open. |
| How long an undo may take to reverse something | As long as it needs (step 1.4) | The 24 hours of F13 are for a yes. The owner was already told that it is undone. |
| A question that is asked again | The same words, with as long to answer it as the first time (step 1.4) | Nobody but the agent may write new words, and there is no agent in phase 1. |
| What an "Always do this" let through and has not run when the rule ends | Is decided again (step 1.4) | A rule that was taken back lets nothing through. |
| An undo when the action runs now, cannot be reversed, or nobody knows whether it was done | The answer stands and the owner is told why, but an "Always do this" that came with it ends all the same (step 1.4) | The owner took it back, so no more money may move by it. |
| When the first action that a new "Always do this" covers runs | After the 10 minutes in which the answer that made the rule can be undone (step 1.4) | F12 says so for the yes itself. This is the same yes. |
| What an action that says it can be taken back needs | A service that takes it back, or the program does not compile (step 1.4) | An undo must not promise what nobody does. |
| A yes while everything is stopped | Is refused. A no and an undo are taken (step 1.5) | Nothing may be approved that the stop then has to refuse. |
| What an agent wanted to do alone when the stop came | Is refused and does not come back by itself (step 1.5) | F15 brings back what the owner said yes to. The agent proposes the rest again. |
| A team that is made during a stop | Stands still too, until the owner starts it (step 1.5). Once every team works again the stop is over | A stop is for all work. |
| A start and a stop pressed at almost the same time | The stop wins (step 1.5) | Standing still for a moment too long does no harm. |
| Standing rules stored in the gate, shown in Memory | Yes | The gate must not depend on the memory module to decide. |

## Not yet specified

- Nothing known beyond F12 to F18, F22, F23 and F47, which are working choices until the owner
  confirms them.

## Progress

| Step | Status | Pull request | Verified by |
| --- | --- | --- | --- |
| 1.0 Records | Merged, 28 December. The example questions are part of step 1.6 | #15, #28 | `just test-one runtime_records` exits 0. Words, money, keys and checks were each broken once, and it failed each time. For the guards `d7_every_table_is_closed_to_other_workspaces` failed. `cargo test -p growthos-runtime` holds the example data to the frames. Six faults put in one at a time, each caught by a test. |
| 1.1 Policy | Merged, 28 December | #13 | `just test-one gate_policy` exits 0. Twenty-one faults put in one at a time, each caught by a test. |
| 1.2 Types | Merged, 28 December | #14 | `just test-one gate_types` exits 0. An open field, a copy, an approval that can be spent twice, the test-only way without its feature, and a service that takes the bare action each made it fail. `just types` failed with the test-only feature in the release. |
| 1.3 Store | Merged, 28 December | #16 | `just test-one gate_store` exits 0: 28 tests against a real Postgres. Fifty faults put in one at a time, each caught by a test or the compiler. The search for words depends on the locale of the database, so it is checked again when the host is chosen (step 0.8). |
| 1.4 Time and once | Merged, 28 December | #22 | `just test-one gate_time` exits 0: 31 tests against a real Postgres, with a clock that the test moves. Forty-eight faults put in one at a time: 47 caught by a test. The last one takes away a check that a second one stands behind. |
| 1.5 Stop | Merged, 28 December | #24 | `just test-one r09` exits 0: 23 tests, through the worker and over HTTP, against a real Postgres. Forty-two faults put in one at a time, among them each lock: all caught. |
| 1.6 API | The questions, their answers and Undo are merged, 28 December. The example questions too, and the live events | #29, #30, #35 | `just test-one questions_api` exits 0: 15 tests over HTTP against a real Postgres. Fifty faults put in one at a time: 49 caught by a test. The last one takes away a filter in a query that a second one stands behind. For the live events: `cargo test -p growthos-api --test events` exits 0, and 38 faults put in one at a time were all caught. |
| 1.7 Inbox | Merged, 28 December. The screen is joined to the api of 1.6 | #20 | `just test-one inbox` exits 0, with each frame of the step among the tests. |
| 1.8 One question | Merged, 28 December. The screen is joined to the api of 1.6 | #20 | `just test-one question` exits 0, with each frame of the step among the tests. Of 32 faults put into the two screens, 31 were caught, and the last one changes nothing that can be seen. |
| 1.9 Settings | Merged, 28 December | #31 | `just test-one settings` and `just test-one r09` exit 0: the start names its stop, and the page. `just e2e settings` exits 0 in a real browser. |
| 1.10 Overview | Merged, 28 December | #27, #25 | `just test-one overview` exits 0. 32 faults were put into the screens, one at a time, and each was caught. |
| 1.11 Journey | Two parts, both merged, 28 December. The browser test goes from a proposal to one payment and to the stop. With the live events of 1.6 the question has to come within 5 seconds | #32, #34, #35 | `cargo test --test cli worker` and `just e2e question` exit 0. Ten faults were put into the worker, one at a time, and each was caught. In closing the phase the browser test learned to answer in the inbox with Tab and Enter alone, and to check on each page of the journey that only what the design system lists is pink and that there is at most one blue button (R-35). Two faults put in for these were caught. |
