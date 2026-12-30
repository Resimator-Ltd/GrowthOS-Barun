# Phase 3: Access

Status: draft of 29 December 2026. The owner said on 28 December 2026 to go on with the phases. A step that is
blocked by an open question below waits for its answer. Read each step again against the code before building it.

Goal: the owner sees what the AI costs and who may use what, gives Growth OS a key once, and never sees it again.
Nothing connects to a service without the owner's yes.

Rules proven in this phase: R-03 for a new service, R-19, R-22 for services, R-26 for a provider, and R-27. R-20 must keep
holding when a provider is added.

Part A is planned step by step. Part B is an outline with its open questions, and gets its steps when part A is merged.

## Always / Never

- Always: a key goes up once, is tried, is stored encrypted, and is read only by the code that calls the service.
- Always: tests use an invented key and a service on the same machine. No test and no CI job calls a real service.
- Always: only the owner, signed in, adds, replaces or removes a key. An agent can only propose, and a proposal of the
  class `secret_change` waits for the owner in the gate.
- Never: a key in a response, a log, an error, a picture, a prompt, a table other than `secrets`, or the audit log.
- Never: an agent that signs up, pays or accepts terms (R-03). A yes opens the service's own page.
- Never: a text of a provider or a service on the page or in the log when a key was used. It can repeat the key. Our own words
  say what happened.
- Never: an address or a region that is typed in. Both come from the code of the provider (F72).
- Never: a row on the page for a provider or a service that Growth OS cannot connect to yet.

## Part A: costs, and a model provider with its key

### Step 3.1: What the AI costs (Size: M)

- Acceptance criteria:
  - `/access` shows "Costs and access" with the providers that are in the database, how many of their models are in use, where they
    run, what they cost this month and when they were last used. Below it "AI spend this month" and "Cost per finished
    task" for this month and the last one. Every figure comes from `model_calls` and `tasks`.
  - A month is the owner's calendar month, as for an agent's limit. A call that is still going on is left out, and one whose
    answer never came counts with the most it can cost, as in Models. The two pages never disagree.
  - A finished task is one that is done. It costs what all its calls cost, also those of its checker and of earlier tries.
  - Loading, no provider and "could not load" are built. "Costs and access" in Settings leads to the page.
- Verification command: `just test-one access_costs`
- Files likely touched: `crates/runtime/src/costs.rs`, `crates/connect/src/models.rs`, `crates/api/src/access.rs`,
  `frontend/src/routes/access/*`.
- Test seams: HTTP against a real Postgres, and the rendered route.
- Frames: `R7-Access` without its connections.
- Blocked by: none. The sum of the agents' limits stands beside what was spent, until there is a limit of its own (F76).

### Step 3.2: A limit for a provider (Size: M)

- Acceptance criteria:
  - The owner sets the limit a month of a provider in its dialog. Before a call that could pass it, the router takes the backup
    when that is of another provider, and else the work waits, as at an agent's own limit. Two calls at the same moment cannot pass it
    together. An agent's own limit and R-20 still hold.
  - From 80% on the page says so, and at 100% the owner is asked once a month, by the agent whose step did not fit (F75).
  - What was spent is always counted from `model_calls` and never stored a second time. `connect` keeps the limit and gives it to
    the router with the model, so neither reads the other's tables.
- Verification command: `just test-one provider_limit`
- Files likely touched: a migration, `crates/connect/src/models.rs`, `crates/domain/src/models.rs`, `crates/runtime/src/limit.rs`,
  `crates/runtime/src/router/*`, `crates/gate/src/log.rs`, `crates/api/src/access.rs`, `frontend/src/routes/access/*`.
- Test seams: the router with a scripted provider and a real Postgres.
- Frames: `R7-Access-Provider-Limit`, the limit in `R7-Access-Provider-Manage` and in `R7-Access-Provider-Manage-2`.
- Blocked by: 3.1, F71, F74, F75.
- Trigger path: second review.

### Step 3.3: The vault (Size: M)

- Acceptance criteria:
  - `secrets` holds each value encrypted with a data key of its own, and the data key wrapped by the master key. What is
    stored is bound to its workspace, its row, its kind and the provider that it belongs to, so a value does not open in
    another place, and a provider that is pointed at the secret of another one gets nothing. A wrong or missing master key stops the program
    at the start with the name of the setting and never its content. A command makes the key, and another one puts a new master key in place
    of the old one.
  - The value lives in a type that cannot be printed, logged or serialised, which a compile-fail test proves. `api` can make one from
    what the owner typed and hand it on, and only `connect` can read it. It is wiped from memory wherever we hold it. The memory of the
    server that receives a request cannot be promised, nor what `ring` works out from a key while it encrypts.
  - The canary: an invented key is stored, every endpoint is called, every error of the vault is provoked, and the key is in
    no response and no log line, whole or in part (R-19). It runs again in 3.4 and 3.5.
- Verification command: `just test-one r19`
- Files likely touched: a migration, `crates/connect/src/vault.rs`, `src/main.rs`, `.env.example`, and what starts the program in
  development, in CI and in the browser tests.
- Test seams: the vault's functions against a real Postgres, and the canary over HTTP.
- Blocked by: F69, F70, F71.
- Trigger path: second review.

### Step 3.4: Add a provider with its key (Size: M)

- Acceptance criteria:
  - "Connect and test" tries the key at the provider before anything is kept. A refused key shows the reason at the field,
    keeps the focus, and stores nothing. The reason is in our words. A provider that does not answer is not told as a refused key.
    A call with a key follows no redirect.
  - Afterwards the provider is connected with its limit, its models can be chosen in Models, and the log says who connected it
    and when. The field for the key is empty again, and nothing on the page or in the browser's storage holds it.
  - Where the provider runs, its address, its models and their prices come from its adapter. Only Mistral can be
    connected in this step.
  - A model that may not see personal data gets no work with it and no memories (R-20, F60, point 9). The router leaves them out, which
    a test proves.
  - The owner chooses among the providers that Growth OS has an adapter for (F24, F72). None is chosen in advance.
  - No provider's key is read from the server's settings, which a test proves. Nothing but a test can send a call to another
    address, which `scripts/check-release.sh` proves.
- Verification command: `just test-one connect_provider`
- Files likely touched: `crates/connect/src/providers/*`, `crates/runtime/src/router/*`, `crates/gate/src/log.rs`, `crates/api/src/access.rs`,
  `frontend/src/routes/access/*`.
- Test seams: HTTP against a real Postgres, with a provider on the same machine.
- Frames: `R7-Access-Provider`, `R7-Access-Provider-Error`, `R7-Access-Provider-Added`.
- Blocked by: 3.2, 3.3, F72, F74, and 2.8 built and merged. It does not wait until 2.8 was tried.
- Trigger path: second review.

### Step 3.4b: One more provider (Size: S, once for each)

- In this order: OpenAI by key, Claude models, Gemini models, DeepSeek. The owner said on 30 December 2026: "Just build everything."
- Acceptance criteria:
  - The provider can be chosen in "Add a model provider", and everything in 3.4 holds for it. Its adapter is written from its
    current documentation, and `docs/architecture/integrations.md` says where it runs, what it costs and when that was read.
  - Once the owner has connected it, step 2.0 is done for it. Until then it counts as built and not tried.
  - One outside the EU is never asked about work with personal data, nor about a memory with personal data (R-20, F60).
- Verification command: `just test-one connect_provider`
- Files likely touched: `crates/connect/src/providers/*`, `docs/architecture/integrations.md`, `frontend/src/routes/access/*`.
- Test seams: as in 3.4.
- Frames: `R7-Access-Provider-OpenAI-Key`, `R7-Access-Provider-OpenAI-Key-Added`, `R7-Access-Provider-Claude`,
  `R7-Access-Provider-Claude-Added`.
- Blocked by: 3.4. The owner answered F60, point 9, on 30 December 2026.
- Trigger path: second review.

### Step 3.5: Replace a key, and remove a provider (Size: M)

- Acceptance criteria:
  - A new key is tried first and then takes the place of the old one, which is deleted. A refused one leaves the old one.
  - "Remove" says which agents move to which backup and what that costs, then deletes the key. The last connected provider
    cannot be removed. When an agent would be left without a model and another one as its backup, the removal is refused, and the page
    leads to Models, where the owner chooses. Nobody else picks a model.
  - What the provider did and cost stays, and the page says "Not connected. Removed today."
- Verification command: `just test-one remove_provider`
- Files likely touched: `crates/connect/src/providers/*`, `crates/runtime/src/choices.rs`, `crates/gate/src/log.rs`, `frontend/src/routes/access/*`.
- Test seams: HTTP against a real Postgres.
- Frames: the rest of `R7-Access-Provider-Manage` and `R7-Access-Provider-Manage-2`, `R7-Access-Provider-Remove`,
  `R7-Access-Provider-Removed`.
- Blocked by: 3.4.
- Trigger path: second review.

### Step 3.6: The journey of a key (Size: S)

- Acceptance criteria:
  - One browser test: a key is refused, the right one is added and tested, one agent does a task with it, and its cost
    stands in "Costs and access". The key is in no page, no response and no log line of the whole run.
  - The accessibility check passes on the page and in each dialog.
- Verification command: `just e2e access`
- Files likely touched: `frontend/e2e/access.spec.ts`.
- Test seams: the whole stack in a browser.
- Blocked by: 3.5.

After 3.6 the phase has reached what the roadmap ends it with: a key is added, tested, used by one agent, and never shown
again.

## Part B: new services, an outline

It gets its steps, with their criteria, after 3.6, and its questions go to the owner together. No service is connected before.

| Slice | Frames |
| --- | --- |
| One service, and who may use it: read only, or change too. An agent that is not named is refused where the service is called, from its next call on (R-22). | `R7-Access`, `R7-Access-Remove`, `R7-Service`, `R7-Service-Who`, `R7-Service-Unused` |
| An agent asks for a service. A yes only opens the service's own page (R-03). A "no" with a reason becomes a lesson in Memory. | `R7-Request`, `R7-Request-OtherWay`, `R7-Request-Declined`, `R7-Request-Key`, `R7-Request-Key-OtherWay`, `R7-Request-Key-Declined`, `R1-Inbox-Service` |
| Sign in at the service, or with its key. | `R7-Request-Connect`, `R7-Request-Connected`, `R7-Request-Cancelled`, `R7-Request-Key-Connect`, `R7-Request-Key-Connected`, `R7-Access-Connect`, `R7-Access-Expired` |
| The trial of 14 days (R-27). | `R7-Service-TrialEnd`, `R7-Service-Kept` |
| The owner suggests a service. | `R7-Access-Suggest`, `R7-Access-Suggested`, `R7-Request-Yours`, `R7-Request-Yours-Declined`, `R7-Request-Yours-Connect`, `R7-Request-Yours-Connected` |
| Many services. | `R7-Access-Many`, `R7-Access-Search`, `R7-Access-Search-None`, `R7-Access-Filter`, `R7-Access-Filter-InUse`, `R7-Access-Filter-Idle`, `R7-Access-Filter-Off` |

What has to be answered first:

- **Which real service is the first?** Each one starts with a spike. A practice service proves only our side.
- **Who reads the terms and checks the need,** before agents can be hired, and how does the page with the terms get onto the list of pages that an agent may
  read? Needs step 2.5.
- **Where does "Find another way" live, and the reason of a "no"?** The gate knows yes and no.
- **The way back from the service's page.** The cookie of the owner's session does not come along from another site, and it must not
  be loosened. It needs an open address with a mark of its own, which is short-lived, works once and is bound to the browser that left.
- **How a sign-in is renewed, and how it is ended at the service** when the connection is removed.
- **The removal after 7 days without an answer (R-27).** The gate allows no such step without a yes. What happens during an
  emergency stop, and how is it undone (R-08) when a secret is deleted?
- **The tables:** `connections`, `service_requests`, who may use what, and the mark of a sign-in that has begun.

## Deferred, with the reason

| Frames | To | Why |
| --- | --- | --- |
| `R7-Access-Provider-Plan`, `R7-Access-Provider-Plan-Added`, `R7-Access-Plan-Limit` | After OpenAI approved Growth OS (F73) | The owner has to ask OpenAI for it. |
| "Another provider, by its address" in `R7-Access-Provider` | No phase | It would send a key to any address (F72). |
| `R7-Access-Provider-Manage-3` | After the Jev spike (Q17) | The decision model's API is not known. |
| `R7-Access-Limit` | Phase 6 | It is the limit for the AI of the whole company, which leads to Budgets (F76). |
| `R7-Request-Pay`, `R7-Request-Pay-Approved`, `R7-Request-Pay-Declined` | Phase 6 | A charge needs budgets and a payment. |
| "Change" at "All agents" | Phase 6 | It leads to Budgets. |
| `R7-Hire-1`, `R7-Hire-2`, `R7-Hire-3` with its states, `R7-Hire-4`, `R7-Hire-5`, `R7-Test`, `R7-Test-Failed`, `R7-Trial`, `R7-Review`, `R7-Chart-Copy`, the frames `R7-Performance` with their states, the suggestions in `R7-Models`, `R7-Memory-Add` | Later in this phase | See "Not yet specified". |
| Alerts to a phone, in `R8-Settings` | Not placed yet | They need a service that sends them (F16), so they come after part B. |
| "See the last check" | When a security reviewer works | It is a weekly task of an agent, which needs step 2.9 first. |

## Decision log

| Decision | Chosen option | Why |
| --- | --- | --- |
| Costs before keys | Yes | It needs no answer and no secret, and the page is the place for the rest. |
| The limit before the first real key | Yes | A real key must never work without a limit. |
| A provider's own words when it refuses a key | Never shown or kept | They can repeat the key. The frame has words of ours. |
| Trying a key in the tests | A provider on the same machine | No test may use a real key. |

## Not yet specified

- Hiring, tests on past work, the trial of an agent, the monthly review, "Performance" and the suggestions in Models (F25, F30).
  They need finished work of real agents. They get steps of their own when step 2.9 has run, still in this phase.
- "Add a file" in Memory (F30). It is a file upload, which the owner decides on first.

## Progress

| Step | Status | Pull request | Verified by |
| --- | --- | --- | --- |
| 3.1 What the AI costs | Merged | [#58](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/58) | `just check`, `just e2e`, `cargo test -p growthos-api --test access` |
| 3.2 A limit for a provider | Merged | [#60](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/60) | `just check`, `just e2e`, `just test-one provider_limit` |
| 3.3 The vault | Merged | [#62](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/62) | `just check`, `just e2e`, `just types`, `just test-one r19` |
| 3.4 Add a provider | In review. Built from the documentation, and not tried with a real key until step 2.0 (F83) | [70](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/70) | `just test-one connect_provider` exits 0: 6 tests of the adapter and the database, 3 over HTTP and 12 of the page. Thirty-two faults put in one at a time, each caught |
| 3.4b More providers | OpenAI (F86) is merged. Claude models (F87) are too. DeepSeek (F88) and Gemini models (F89) are in review | | `just test-one connect_provider` and `just test-one provider` exit 0. All are built from their documentation and not tried with a key |
| 3.5 Replace and remove | Replacing is in review (F84). Removing comes with the second provider of 3.4b, because the last one cannot be removed | [72](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/72) | `just test-one connect_provider` exits 0, with one more test of the database, two over HTTP and six of the page. Nineteen faults put in one at a time, each caught |
| 3.6 The journey of a key | Not started | | |
| Part B | An outline | | |
