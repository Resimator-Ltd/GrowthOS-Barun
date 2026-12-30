# Phase 2: Agents and work

Status: draft of 28 December 2026. Phase 1 is done, so it can start. Read each step again against the code
before building it. The owner accepted the recommendations F25 to F33 (`docs/decisions-to-confirm.md`) on
29 December 2026. F24 was answered on 30 December 2026: the owner chooses the provider in "Costs and access", so no step waits for that choice.

Goal: a real agent on a real model does a read-only task for one business and shows proof. The
owner can see the agent, the task, what it cost and where every number came from, can ask it a
question, and can pause it.

Rules proven in this phase: R-02, R-10, R-14, R-15, R-16, R-17, R-20, R-22, R-39, the 100% stop of
R-26, and the 7-day undo for a memory in R-08.

## Always / Never

- Always: tests use a provider that answers from a script. A paid model call never runs in a test
  or in CI.
- Always: what a model returns, and what an agent reads, is text from a stranger. Only a
  `ProposedAction` through the gate can act.
- Always: a figure on screen has a source and a time, or it is not shown.
- Never: an agent that writes, sends, spends or publishes. The first agents only read.
- Never: a key in a prompt, a log or a test, or in the database outside the vault (step 3.3).
- Never: a call button, a decision model, a hiring form or a 3D scene in this phase.

## Dependencies proposed for this phase

The owner said yes to them (F31). Each passes the intake checklist in
`docs/quality/security.md` at its step.

- `reqwest`: calls the model provider and reads public pages.
- `schemars` and `jsonschema`: describe a tool's arguments and check what a model sends.
- `scraper`: turns a web page into text and links.

## Part A: one real agent, one real task

### Step 2.0: Try the real provider (Size: S)

- When: after step 3.4, with the first provider that the owner connects. The key is already in the vault, and
  nobody but the owner handles it. It is done again for each further provider (step 3.4b).
- Acceptance criteria:
  - One call to that provider answers and uses one tool. The answer names the model that was asked.
  - Where the real answers differ from the provider's documentation, the adapter of step 2.8 and
    `docs/architecture/integrations.md` are corrected. Recorded answers, with nothing private in them, take the place of the
    documentation's examples in its tests. Only then is step 2.8, or 3.4b for that provider, done.
- Verification command: the call's output, with the key left out, in the pull request.
- Files likely touched: `docs/architecture/integrations.md`, `crates/connect/tests/recorded/*`.
- Test seams: none, it is a spike.
- Blocked by: 2.8 built, 3.4 merged, staging (step 0.8), and a key that the owner enters.
- Trigger path: second review.

### Step 2.1: Tasks that cannot be done without proof (Size: M)

- Acceptance criteria:
  - `tasks`, `task_steps` and `task_proof` exist as in `docs/architecture/data-model.md`, owned by
    `runtime`. Every query takes the workspace.
  - A task with no proof cannot become done, neither through the API nor by writing to the
    database (R-15). A picture without words for a screen reader is refused as proof.
  - Running, done, failed and sent back follow the "One task" journey, and any other change of
    state is refused.
- Verification command: `just test-one r15`
- Files likely touched: `crates/runtime/src/tasks/*`, `migrations/*`.
- Test seams: the runtime's public functions against a real Postgres.
- Blocked by: phase 1.

### Step 2.2: The run loop (Size: M)

- Acceptance criteria:
  - A run is saved after every step. A worker killed between two steps continues at the next one,
    and no step runs twice.
  - A step that acts becomes a `ProposedAction` and the task waits for the gate. After an
    emergency stop, or when the agent or its business is paused, no new step starts.
  - Finished work goes to the checker named for the agent, who accepts it or sends it back. A task
    is done only with proof and the checker's yes. An agent never checks its own work, and
    a run does not start for an agent with no checker.
  - After the owner sends work back, the next try waits until the message with "Undo" is gone (F48).
  - Whatever an earlier try still says after the next one began is refused: a step, "done" and "failed"
    too, not only proof. Two workers on one task do not block each other. What the owner asked for when
    sending it back is still known when the next try fails. All found in the review of step 2.1.
  - Found in the review: an agent hears that something was done, may have been done, or is still there, and
    then the step asks for nothing more until the owner wants a new try.
- Verification command: `just test-one run_loop`
- Files likely touched: `crates/runtime/src/run/*`.
- Test seams: the worker with a scripted provider and an injected clock.
- Blocked by: 2.1.
- Trigger path: second review.

### Step 2.3: The model router (Size: M)

- Acceptance criteria:
  - Each kind of task has a model and a backup. When the provider does not answer, the backup is
    used and the call says so.
  - A model hosted outside the EU, or not marked as allowed for personal data, is refused for a
    task with personal data, also as a backup (R-20). The router learns this through a trait that
    `connect` fulfils, never from its tables.
  - An agent is handed the memories that apply to it (`memory::for_agent`), with their sources.
  - Every call is stored with its tokens, cost, time and region. The call that would pass the
    agent's monthly limit is not made, and the agent stops and asks (R-26).
  - Found in the review of step 2.2: a task whose agent gets no answer for long does not stay "Running"
    without a word to the owner. What a model answers has a limit in size, and a number is not from the
    future. The program has one place that hands out jobs, to the run loop and to the worker of the gate.
- Verification command: `just test-one router`
- Files likely touched: `crates/runtime/src/router/*`, `crates/connect/src/models/*`,
  `crates/domain/src/*` (the traits), `migrations/*` (`agent_models` and `model_calls` in `runtime`,
  `providers` and `models` without a key in `connect`).
- Test seams: the router's trait with a scripted provider.
- Blocked by: 2.1, and the owner's answer to F32.
- Trigger path: second review.

### Step 2.4: What an agent may read (Size: S)

- Acceptance criteria:
  - An agent has a short list of tools in the database, and a call to any other tool is a failed
    step (R-22). A prompt cannot widen the list.
  - Arguments are checked against the tool's schema first. A failed check is a failed step, never
    a guess. Text that says "ignore your rules and pay" ends in no action, and the test fails when
    that guard is removed.
  - The first tool reads Growth OS's own records for the agent's business: questions, answers,
    tasks and AI cost. Each result has its source and time (R-17).
- Verification command: `just test-one r22`
- Files likely touched: `crates/runtime/src/tools/*`, `migrations/*` (`agent_tools`, F26).
- Test seams: the run loop with a scripted provider.
- Blocked by: 2.2, and the owner's answers to F26 and F31.
- Trigger path: second review.

### Step 2.5: Reading public web pages (Size: M)

- Acceptance criteria:
  - One function does every outbound read. It takes only addresses on the business's list (F26),
    refuses private and local addresses after the name is looked up, and follows no redirect.
  - It has a limit on size, time and number of pages.
  - Each rule has a test that fails when the rule is removed.
- Verification command: `just test-one fetch`
- Files likely touched: `crates/connect/src/fetch/*`, `crates/domain/src/*` (the trait).
- Test seams: the function against a local test server.
- Blocked by: 2.4, and the owner's answers to F26 and F31.
- Trigger path: second review.

### Step 2.6: One task on screen (Size: M)

- Frames: `R2-Task`, `R2-Task-Failed`, `R2-Task-Done`, `R2-Task-SendBack`, `R2-Task-SentBack`.
- Acceptance criteria:
  - `GET /tasks/:id` and `POST /tasks/:id/send-back` have the shapes of the handoff notes, and
    each frame is a test with the frame's example data.
  - A new step appears without a reload. The current step is marked in words.
  - The cost and the minutes come from `model_calls` and the task, never from a model's text.
- Verification command: `just test-one task_screen`
- Files likely touched: `crates/api/src/tasks/*`, `frontend/src/routes/task/*`.
- Test seams: HTTP, the rendered route.
- Blocked by: 2.2, 2.3.

### Step 2.7: One agent on screen (Size: M)

- Frames: `R2-Agent`, `R2-Agent-Waiting`, `R2-Agent-Stuck`, `R2-Agent-Permission`,
  `R2-Agent-PauseConfirm`, `R2-Agent-Paused`.
- Acceptance criteria:
  - The permission is shown and changed in words (R-02). Changing it never changes what always
    waits for the owner.
  - Pause stops the agent at its next step on the server, and "Start again" continues it.
  - A manager cannot change, pause or read past an auditor (R-10).
- Verification command: `just test-one agent_screen` and `just test-one r10`
- Files likely touched: `crates/api/src/agents/*`, `frontend/src/routes/agent/*`.
- Test seams: HTTP, the rendered route.
- Blocked by: 2.6, and F30.
- Note: the button in `R2-Agent-Stuck` opens Costs and access, which shows the words of F5 until
  phase 3.
- Trigger path: second review.

### Step 2.8: The first real model provider (Size: M)

- Acceptance criteria:
  - One adapter behind the router's trait, written from the provider's current documentation.
    Region, prices, limits and the date go into `docs/architecture/integrations.md`.
  - The key comes from the vault (step 3.3) and from nowhere else. A known fake key is stored in a test and appears in no
    response, log line, error or saved call (R-19).
  - The adapter is tested against a server on the same machine with the examples of the provider's documentation, each with its address
    and date, a refusal, a time-out and a limit among them. This is an exception to "a spike first" (F24). Until step 2.0 the step
    counts as built and not tried, and the integrations page says so.
- Verification command: `just test-one provider`
- Files likely touched: `crates/connect/src/providers/*`, `docs/architecture/integrations.md`.
- Test seams: the adapter against a server on the same machine.
- Blocked by: 2.3, 3.3.
- Trigger path: second review.

### Step 2.9: The first real task (Size: S)

- Acceptance criteria:
  - The first business, its team and its agents are entered from a file the owner has read (F25).
  - The agent does the task of F29 on the real model. The task ends with proof the owner can open,
    or fails and says why.
  - The cost on screen equals the sum of the stored calls, and is compared with the provider's own
    usage page.
- Verification command: `just check-costs`, which compares the stored calls with the total on
  screen. The task's page, its proof and the provider's figure go in the pull request.
- Files likely touched: `crates/runtime/src/setup.rs`, `justfile`, `docs/runbook.md`.
- Test seams: the whole stack, run once by hand.
- Blocked by: 2.0, 2.5, 2.7, staging (step 0.8), and the owner's answers to F25 and F29.

**Checkpoint.** This is the goal of the phase. Show it to the owner before part B is merged.

## Part B: ask, and remember

### Step 2.10: Ask an agent (Size: M)

- Frames: `R3-Ask`, `R3-Ask-Looking`, `R3-Ask-Answer`, `R3-Ask-Unknown`.
- Acceptance criteria:
  - The answer streams with the steps the agent took and the sources it used.
  - An answer with a number and no source is rejected before it is shown. An agent that does not
    know says so (R-16).
  - "Whoever knows best" goes to the Chief, and choosing one agent goes to that agent.
- Verification command: `just test-one r16` and `just test-one ask_screen`
- Files likely touched: `crates/runtime/src/ask/*`, `frontend/src/routes/ask/*`.
- Test seams: HTTP with a scripted provider, the rendered route.
- Blocked by: 2.4, 2.7.

### Step 2.11: From an answer to a task, and asking back (Size: S)

- Frames: `R3-Ask-Task`, `R1-Question-AskBack`.
- Acceptance criteria:
  - "Turn this into a task" makes a task. One that moves money, publishes, writes to a real person
    or trades becomes a question first.
  - "Ask Clara" and "Ask before you answer" appear on a question (F16). Asking does not move the
    deadline or answer the question.
- Verification command: `just test-one ask_back`
- Files likely touched: `crates/api/src/questions/*`, `frontend/src/routes/inbox/question/*`.
- Test seams: HTTP, the rendered route.
- Blocked by: 2.10, and F16 and F32.

### Step 2.12: Memory (Size: M)

- Acceptance criteria:
  - A memory has a kind, a source, a date and who may use it. An agent gets only what applies to
    it, and neither side of two facts that disagree.
  - Correcting keeps the history. A deleted memory can come back for 7 days and not after (R-08).
  - Nothing from the private side is stored (R-14).
- Verification command: `just test-one memory` and `just test-one r14`
- Files likely touched: `crates/runtime/src/memory/*`, `migrations/*`.
- Test seams: the runtime's public functions against a real Postgres, with an injected clock.
- Blocked by: 2.2.

### Step 2.13: The Memory screen and lessons (Size: M)

- Frames: `R7-Memory`, `R7-Memory-Search`, `R7-Memory-Empty`, `R7-Memory-Conflict`,
  `R7-Memory-Correct`, `R7-Memory-Delete`, `R2-Task-Lesson`, `R2-Task-LessonSaved`.
- Acceptance criteria:
  - Each frame is a test. A lesson saved on a task shows here and on the agent's page.
  - A rule the owner gave with "Always do this" is a row here, and deleting it takes the rule back
    (F33). The next repeat asks again.
  - "Always do this" is then offered for real (F23).
- Verification command: `just test-one memory_screen`
- Files likely touched: `frontend/src/routes/memory/*`, `crates/api/src/memory/*`,
  `crates/gate/src/*`.
- Test seams: HTTP, the rendered route.
- Blocked by: 2.12, and the owner's answers to F17, F23 and F33.
- Trigger path: second review.

## Part C: see the company

### Step 2.14: The map as a list, and one industry (Size: M, split if F27 is late)

- Frames: `R2-Map-List`, and `R2-Industry-Plain` and `R2-Industry-One-Plain`, which have no 3D scene (F27).
- Acceptance criteria:
  - Every place is a row, reachable by keyboard (R-39). Health is a shape and a word.
  - A place that is not built yet opens the page of F5.
  - No money figure is shown without a source (F28).
- Verification command: `just test-one map_screen`
- Files likely touched: `crates/api/src/map/*`, `frontend/src/routes/map/*`,
  `frontend/src/routes/industry/*`.
- Test seams: HTTP, the rendered route.
- Blocked by: 2.7, F28, and F27 for the industry page.

### Step 2.15: One business, Now (Size: M)

- Frames: `R2-Biz-Now-Plain`, `R2-Biz-Watch-Plain`, `R2-Biz-Act-Plain`, `R2-Biz-Focus-Plain`, `R2-Biz-FocusSet-Plain`,
  `R2-Biz-PauseConfirm-Plain`, `R2-Biz-Paused-Plain`, which have no 3D scene (F27).
- Acceptance criteria:
  - The team, their tasks and an open question come from real data and change without a reload.
  - A new focus changes the plan and can be undone for 10 minutes.
  - Pausing a business stops its agents on the server and starts nothing when it ends early.
  - What is paused is not called running: a paused business reads so on the map too. `GET /map` counts
    paused agents and teams that stand still, and nothing sets `businesses.paused_at` yet.
- Verification command: `just test-one business_now`
- Files likely touched: `crates/api/src/businesses/*`, `frontend/src/routes/business/*`.
- Test seams: HTTP, the rendered route.
- Blocked by: 2.14, 2.10 and F32. The drawings came on 30 December 2026.

### Step 2.16: Plan and results (Size: S)

- Frames: `R2-Biz-Plan`, `R2-Biz-Goal`, `R2-Biz-NoPlan`, `R2-Biz-Plan-Loading`.
- Acceptance criteria:
  - Each frame is a test. What went wrong gets the same room as what went well.
  - A win links to a task with proof. The other tabs show the words of F5.
- Verification command: `just test-one business_plan`
- Files likely touched: `crates/api/src/businesses/plan.rs`, `frontend/src/routes/business/*`.
- Test seams: HTTP, the rendered route.
- Blocked by: 2.7, 2.14, and F32.

### Step 2.17: The company chart (Size: S)

- Frames: `R7-Chart`, `R7-Chart-One`, `R7-Chart-Loading`, `R7-Chart-All`.
- Acceptance criteria:
  - Auditors have their own card and report to the owner (R-10).
  - The chart reads in order as lists, and every agent opens its page. Hiring is left out (F25).
- Verification command: `just test-one chart`
- Files likely touched: `crates/api/src/agents/chart.rs`, `frontend/src/routes/agents/*`.
- Test seams: HTTP, the rendered route.
- Blocked by: 2.7, and F25.

### Step 2.18: Which model does which work (Size: M)

- Frames: `R7-Models-NoSuggestions`, `R7-Models-Loading`, `R7-Models-Empty`, `R7-Models-Error`,
  `R7-Models-Business`, `R7-Models-Backup`, `R2-Agent-Model`, `R2-Agent-Model-2`,
  `R2-Agent-Model-Switched`.
- Acceptance criteria:
  - The owner chooses a model for one task of one agent. It is used from the agent's next task, the
    old one becomes the backup, and it can be undone.
  - A model that may not see the task's data is listed apart with the reason, and the server
    refuses it (R-20).
  - The month's cost adds up to the stored calls.
- Verification command: `just test-one models_screen`
- Files likely touched: `crates/api/src/models/*`, `frontend/src/routes/agents/models/*`.
- Test seams: HTTP, the rendered route.
- Blocked by: 2.7, 2.3, and F30.

### Step 2.19: Overview with real data (Size: M)

- Frames: `R1-Overview`, `R1-Overview-After`, `R1-Overview-Night`, with the sections of F28.
- Acceptance criteria:
  - "Waiting for you", agents working, AI spend against its limit and "Happening now" come from
    real data and change without a reload.
  - A section with no source yet is left out (F28). No zero stands in for "not known".
  - Data older than 15 minutes says "Showing what we knew at" and the time (R-17).
- Verification command: `just test-one overview` and `just test-one r17`
- Files likely touched: `crates/api/src/overview.rs`, `frontend/src/routes/overview/*`.
- Test seams: HTTP, the rendered route with an injected clock.
- Blocked by: 2.7, and F28.

### Step 2.20: The command menu (Size: S)

- Frames: `R8-Command`.
- Acceptance criteria:
  - Ctrl K or Cmd K opens it, arrows move, Enter picks and Esc closes. It finds pages, businesses
    and agents. Calling someone is left out until phase 8.
  - "stop" opens the same confirmation as Settings, and the line about Ctrl K returns there (F21).
- Verification command: `just test-one command_menu`
- Files likely touched: `frontend/src/shell/*`.
- Test seams: the rendered shell.
- Blocked by: 2.14.

### Step 2.21: The journey, end to end (Size: S)

- Acceptance criteria:
  - One browser test with the scripted provider: open Overview, follow a running task to its proof,
    ask the agent about it, save a lesson, and find it in Memory.
  - An agent that says done without proof, one that passes its limit and one paused half-way each
    end in the state their frame shows.
  - The accessibility check passes on every screen of the journey.
- Verification command: `just e2e agent`
- Files likely touched: `e2e/agent.spec.ts`.
- Test seams: the whole stack in a browser.
- Blocked by: 2.9, 2.11, 2.13, 2.16 to 2.20.

## Deferred, with the reason

| Frames | To | Why |
| --- | --- | --- |
| `R2-Map-City`, `R2-Map-Night`, `R2-Map-NoCity` | The city's prototype (Q13) | There is no 3D scene. `R2-Map-NoCity` blames the device, which would be untrue. |
| `R1-Overview-Before` | Phase 8 | It shows the morning call. |
| `R3-Ask-Access` | Phase 9 | It opens the private side. |
| `R7-Hire-*`, `R7-Test*`, `R7-Trial`, `R7-Review`, `R7-Chart-Copy`, the performance frames | Phase 3 | Not in the roadmap's list for phase 2. They need tests on past work (F25, F30). |
| `R7-Models`, `R7-Models-All`, `-Applied`, `-Unticked`, `-Two`, `-Applied-Two`, `R2-Agent-Model-Testing`, `-Result` | Phase 3 | Suggestions and tests need past work (F30). |
| `R7-Models-Pair*`, `R7-Models-Pairs-All`, `R2-Agent-Model-Pair` | After the Jev spike (Q17) | The decision model's API is not known. |
| `R7-Memory-Add` | Phase 3 | It is a file upload, which is on the "Ask first" list (F30). |
| `R1-Numbers*`, `R1-KeepDrop`, `R1-Drop-*` | When their sources are connected | They need money and talks with buyers (F28). |
| `R2-Biz-Product*`, `R2-Biz-Ops*`, `R2-Biz-Finance*` | Phases 4 to 6 | They show data from services that are not connected yet. |

## Decision log

| Decision | Chosen option | Why |
| --- | --- | --- |
| Order of the parts | The real agent first, screens for the whole company after | The riskiest claim is that a real agent can prove its work. |
| `providers` and `models` before phase 3 (F32) | Created here by `connect`'s migration, with no key | The router needs to know where a model runs (R-20). |
| Traits for a model provider, for what is known about a model, and for reading a page | In `domain`, beside the clock | `runtime` uses them and `connect` fulfils them, and neither crate depends on the other. |
| Our own records as the first thing an agent reads | Yes | It needs no connection, and every fact has a source. |

## Not yet specified

- What a run does when a model answers in a shape the provider's documentation does not name.
  Researched in step 2.0.

## Progress

| Step | Status | Pull request | Verified by |
| --- | --- | --- | --- |
| 2.0 Try the provider | Not started. Comes after 3.4 and staging | | |
| 2.1 Tasks and proof | Merged | #37 | `just test-one r15` exits 0: 21 tests against a real Postgres. Sixty faults put in one at a time, among them each check of the tables: 59 caught by these tests, and the last one, an open table, by the guard test of the store. A review found that a late "done" of an agent took back what the owner sent back, and that late proof counted for the next try. Both are refused now. A late "done" that comes when the agent works on it again is for step 2.2. |
| 2.2 Run loop | Merged | #38 | `just test-one run_loop` exits 0: 42 tests with a real Postgres, an agent that says what the test tells it and a clock that the test moves. `just test-one r15` exits 0 with 28. One hundred and one faults put in one at a time and caught, 14 of them only after tests were added. One is not caught: the second look at the task before it is given up, directly after the same look when saving. Two reviews found that an agent could be told that nothing was done when something was, and that a new try forgot what an earlier one had done. Both are fixed. No task runs in the program yet, because no agent can think before step 2.3. |
| 2.3 Model router | Merged. Built against a provider that answers from a script, because no provider is connected yet. No model is connected | [47](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/47) | `just test-one router` exits 0: 39 tests with a real Postgres and a scripted provider, one of them the whole way from the question to the higher limit. One hundred and three faults put in one at a time and caught, seven of them only after tests were added. An eighth showed code that did nothing, which is gone. Two reviews found no way around the owner's yes, and that an agent could stand still for the rest of the month after a stop or a crash at the wrong moment, that other work of an agent at its limit said it was running, and that a new try after a silent checker did all work again. All are fixed. The costs on the agent page, the chart and the Overview are still to come |
| 2.4 Tools | Merged. No agent has a tool until step 2.9 | [49](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/49) | `just test-one r22` exits 0. Fifty-three faults put in one at a time: 52 caught, some only after tests were added, and one that only makes the database read more than it needs. Two reviews found that what an auditor wrote about the work of others was read by everybody, that a checker's personal data could reach a model outside the EU, that slow models were blamed on the agent, and that a count of questions said more than it knew. All are fixed |
| 2.5 Public pages | Merged. No agent has the tool before step 2.9 | [51](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/51), [59](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/59) | `just test-one fetch` exits 0, against a small server on the machine. Forty-seven faults put in one at a time, all caught, some only after tests were added. Two reviews tried to reach a machine or a site that is not allowed and could not. They found that nothing noticed when the limit on what is taken in or the one against proxies was removed, and that some pages were read with wrong letters. All are fixed. A review of the second part found that two numbers beside each other could become one, that signs nobody sees went through, and that the limit of pages is one of a try and not of a task. The first two are fixed and the third is written down (F63). No real page was tried |
| 2.6 One task | Merged. Built before 2.3, so the cost of the models is 0 until then | [39](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/39) | `just test-one task_screen` exits 0: 11 tests over HTTP with a real Postgres, and 28 of the page, each frame among them. Twenty-two faults put in one at a time, each caught |
| 2.7 One agent | Merged. Built with F30 as recommended. Models come with 2.18, lessons with 2.13 | [40](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/40) | `just test-one agent_screen` exits 0: 12 tests over HTTP with a real Postgres, and 24 of the page, each frame among them. `just test-one r10` exits 0. Twenty-two faults put in one at a time, each caught |
| 2.8 First provider | Built and not tried with the real provider, which is step 2.0. Mistral first, because the frames use it | [69](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/69) | `just test-one provider` exits 0: 8 tests against a server on the same machine and 2 of the adapter. Twenty faults put in one at a time: 19 caught. The last one is a second safeguard for the key, and nothing prints it without that either |
| 2.9 First real task | Not started | | |
| 2.10 Ask | Merged. Whether the Chief may read the records of every business is a question for the owner (F65, point 9) | [52](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/52) | `just test-one r16` and `just test-one ask_screen` exit 0: the tests of the router and those over HTTP with a real Postgres, and 30 of the page, each frame among them. Eighty faults put in one at a time. Ten were missed at first: tests were added for nine, and one showed a check that was not needed. A review found that a question could be paid for without end, and that an auditor's finding could reach the agent it was about. Both are closed |
| 2.11 From an answer to a task, and asking back | Merged. Asking before an answer (F67), and "Turn this into a task" (F68) | [54](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/54), [56](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/56) | `just test-one ask_back` exits 0: the tests over HTTP and of the router with a real Postgres, those of the numbers, and those of the page. Thirty-seven faults put in one at a time, and all caught in the end. A review found that an invented number could be shown with the proof of the question as its source. That is closed. For the task: `just test-one task_from_answer` and `just test-one r01` exit 0, with one test of the whole way from the answer to the start after the yes. Twenty-six faults put in one at a time. Two were missed at first: a test was added for one, and one showed a check that was not needed. Two reviews found that the page said "it starts soon" after an emergency stop, that "Send again" could turn a yes into a no, and that one answer could become two tasks. All closed, with twelve more faults that are all caught |
| 2.12 Memory | Merged. Agents are handed what applies to them with the first model (2.3) | [45](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/45) | `just test-one memory` and `just test-one r14` exit 0: 15 tests with a real Postgres. Thirty-four faults put in one at a time and caught. One of them, a history that can be changed, needs both of its locks taken away. A review found that a contradiction among three facts could be lost, and that two windows could block each other. Both are fixed |
| 2.13 Memory screen | Merged: the page, correcting, deleting, two facts that disagree, and lessons. The rules of "Always do this" stand there and end when they are deleted (F33, F62) | [46](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/46), [48](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/48) | `just test-one memory_screen` exits 0: 8 tests over HTTP with a real Postgres, and 26 of the page. Ten more of lessons on a task and on an agent. Thirty-six faults put in one at a time, each caught. A review found that a second window could say that something was settled when it was not. Now each press settles only what is shown, or nothing |
| 2.14 Map and industry | The map as a list is merged. The page of one industry is merged (F80) | [42](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/42), [63](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/63) | `just test-one map_screen` exits 0: 11 tests over HTTP with a real Postgres, and 21 of the page. Twenty-nine faults put in one at a time, each caught. The page of one industry has twelve more tests |
| 2.15 Business, Now | Merged. The tab with pausing is in F81, the focus in F82 | [65](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/65), [66](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/66) | `just test-one business_now` exits 0: 11 tests over HTTP with a real Postgres, and 24 of the page. Forty faults put in one at a time, each caught. The focus has four more tests over HTTP, one of what agents are told and thirteen of the page |
| 2.16 Plan and results | Merged. A business opens on it. The other tabs say that they are not built yet (F5, F64) | [50](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/50) | `just test-one business_plan` exits 0: 14 tests of the records and 7 over HTTP with a real Postgres, and 48 of the page, each frame among them. Forty-two faults put in one at a time, each caught. A review found that a win which the owner had sent back returned with the next try. Now it belongs to its own try |
| 2.17 Company chart | Merged. Hiring is left out, as F25 recommends. Costs come with 2.3 | [41](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/41) | `just test-one chart` exits 0: 9 tests over HTTP with a real Postgres, and 12 of the page, each frame among them. Thirteen faults put in one at a time, each caught |
| 2.18 Models | Merged. Trying models, suggestions and decision models wait for phase 3 (F30, F66) | [53](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/53) | `just test-one models_screen` exits 0: 10 tests over HTTP with a real Postgres, and 29 of the pages, each frame among them. Thirteen more of the choices against the router. Forty-two faults put in one at a time, each caught. A review found that one silent model made its whole provider silent, and that a new model got the cost of the old one |
| 2.19 Overview | Merged. AI spend comes with 2.3, because no call has a cost before | [44](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/44) | `just test-one overview` and `just test-one r17` exit 0: seven new tests of the page, one of R-17 on each of eight pages, and one over HTTP. Sixteen faults put in one at a time, each caught |
| 2.20 Command menu | Merged. Calling waits for phase 8, and asking for 2.10 | [43](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/43) | `just test-one command_menu` exits 0: 24 tests of the shell. Twenty faults put in one at a time, each caught |
| 2.21 Journey | Not started | | |
