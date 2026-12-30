# Architecture overview

Status: proposed on 26 December 2026, and accepted by the owner the same day for the
load-bearing choices. Each choice has a record in `decisions.md` with its status. The owner's
answers are in `docs/decisions-to-confirm.md`.

## What the system has to do

1. Show the owner the state of every business, agent and euro, with the age of every number.
2. Let agents do real work at night and by day: read, write, plan, build, sell.
3. Stop any action that matters until the owner says yes, and prove afterwards what was done.
4. Connect existing tools instead of rebuilding them: mail, ads, payments, outreach, video,
   brokers, model providers.

The second and third are in tension, and the third wins. The architecture is built around one
idea: **an agent can propose anything and can do nothing by itself**.

## Shape

One Rust program, one Postgres database, one React app.

```mermaid
flowchart LR
  subgraph Browser
    UI[React app]
  end
  subgraph Server[One Rust binary, two modes]
    API[api mode: HTTP, events]
    W[worker mode: jobs, agent runs]
    G[Owner gate]
    R[Agent runtime]
    M[Model router]
    C[Connectors]
    V[Secret vault]
  end
  DB[(Postgres)]
  P[Model providers]
  S[Third-party services]

  UI -- REST and server-sent events --> API
  API --> G
  W --> R
  R --> M --> P
  R -- proposes an action --> G
  G -- approved action only --> C --> S
  C --> V
  API --> DB
  W --> DB
  G --> DB
```

- **One binary, two modes.** `growthos api` serves HTTP. `growthos worker` runs jobs and agent
  runs. Same code, same database. They scale apart when they need to, and run as one process
  on a laptop.
- **Postgres is the store, the queue and the event log.** Jobs are rows taken with
  `FOR UPDATE SKIP LOCKED`. Events are announced with `LISTEN`/`NOTIFY` (F47) and sent to the
  browser as server-sent events. No message broker and no cache server until a measurement
  says one is needed.
- **A modular monolith.** Modules are crates with one owner per table. A module reads another
  module's data through that module's functions, never through its tables.

## Modules

Start with six crates. Split a module out when it earns it, not before.

| Crate | Owns | Depends on |
| --- | --- | --- |
| `domain` | Pure types and rules: ids, money, permission levels, action classes, the gate policy as a pure function, the clock trait. No input or output. | nothing |
| `store` | The connection pool, migrations, the transaction helper, the job queue, the live events. | `domain` |
| `gate` | Questions, approvals, standing rules, undo, the emergency stop, the audit log. The only place an action becomes approved. | `domain`, `store` |
| `runtime` | Agents, tasks, steps, proof, the model router, memory. Agents propose actions to the gate. | `domain`, `store`, `gate` |
| `connect` | The secret vault, connections, one adapter per third-party service, webhooks. Side effects need an approval from `gate`. | `domain`, `store`, `gate` |
| `api` | HTTP routes, sign-in, sessions, server-sent events, the OpenAPI document. | all of the above |

The vault is `crates/connect/src/vault.rs` (D4, R-19). Each value is encrypted with a key of its own, and that one
with the master key. A `Secret` and the keys are wiped from memory when they are dropped. What `ring` works out from a
key while it encrypts, the memory of the server that received the request, and what the worker sends to a service with a key are not. Both seals name the workspace,
the row and the kind, and the inner one also the provider, so what is copied to another place does not open there.
`api` makes a `Secret` from what the owner typed, and only `connect` can read one. Only the worker asks a model with it (`Asks`). `api` has the vault too since step 3.4, because it tries a new key and stores it. It opens none.
The program never makes a master key by itself:

- `growthos new-master-key FILE` writes one into a new file and replaces none. The file belongs to the user of the program and
  nobody else may read it, or the program does not start.
- At the first start one row of `secrets` is encrypted with it that holds nothing secret. Every later start of the api and of the worker opens
  that row first. With another key they stop and name the setting.
- `growthos change-master-key` puts a new one in place of the old one. The values stay as they are, and only their own
  keys are wrapped again, all in one step. Meanwhile the new key stands beside the old one, in a file that ends in
  `.new`. When it is interrupted, the same command finishes it. It is run as the user of the program. It replaces the
  file, so the folder outlives a restart, the program can write to it, and in a container the folder is mounted, not
  the file. Before anything changes the command tries whether the file can be replaced. Then the api and the worker
  have to be started again. A backup of the database from before opens only with the old key, so its copy is kept as
  long as that backup.
- Each database has a file of its own. A new key that an interrupted change left behind, and that this database does
  not need, is put aside in a file with `.unused-` in its name, because another database may need it. It can be
  deleted when every database starts.
- A copy of the file is kept apart from the database and its backups. Without it every connection has to be made again.
- Whoever can write to the database reads no key, but can put back one that was deleted, from a backup, until the
  master key is changed. Deleting a secret does not reach the backups either. A key that must not work any more is
  ended at the service.

Business areas (businesses and stages, growth, money, ideas, the private side) begin as
modules inside `runtime` and `api` and become their own crates in the phase that builds them.
The private side becomes its own crate and its own database schema from its first table
(R-12).

## The owner gate

Everything an agent wants to do outside Growth OS is a value, not a call:

```
ProposedAction { class, what, payload, agent, team, business, cost, reversible, run_after,
                 undo_until }
```

The gate turns it into one of three decisions with a pure function, `decide(policy, action)`:

- **Run**: allowed by the agent's permission level, inside its limits, not one of the classes
  that always wait, unless a rule under R-05 covers it.
- **Ask the owner**: creates a Question with the recommendation, why, the cost, what happens
  with no answer and by when (R-06).
- **Refuse**: stopped by the emergency stop, a limit at 100%, a missing right to a service, or
  a rule such as R-03.

Only the gate can make an `Approved<A>` value. A connector's side-effecting function takes one
as an argument, so code that tries to send, pay, post or trade without the gate does not
compile (R-04). The approval is bound to a hash of exactly what the owner was shown. A changed
text or amount needs a new approval.

Every decision, approval, execution and undo is one row in the audit log, with who, what, when
and the proof. The inbox, "Answered today", and the proof on a task are all read from it.

## Agents

An agent is a row: name, face, role, business, permission level, a model per kind of task with
a backup, the services it may use, a monthly limit, a schedule and how it is judged.

A task run is a loop that is saved after every step, so a crash or a restart continues where
it was:

1. Read the task and the memory that applies.
2. Ask the model router for the next step. The router picks the model for this agent and this
   kind of task, checks R-20, meters the cost, and falls back to the backup.
3. Run the step. A step that only reads runs. A step that acts becomes a `ProposedAction` and
   goes to the gate. If it waits for the owner, the task waits too.
4. Collect proof. Without proof the task cannot be done (R-15).
5. Hand it to the checker named for this agent, who says yes or sends it back.

The loop is `crates/runtime/src/run.rs`. Each task has one job in the queue, and each delivery of that
job does one thing: one step, the check, or the start of a new try. It thinks outside a transaction and
saves what came of it, the end of the step and the next delivery together. A worker that lost its job to
another one saves nothing. Nothing begins while the team is stopped or while the agent or the business is
paused. The task hears what became of an action when the owner can no longer undo the answer
(`growthos_gate::end_of`), and that nobody knows, when nobody does. Once something was done or may have
been, the step asks for nothing more until the owner wants a new try. After three proposals of one step that led to nothing, or three times "not
good enough" from the checker, the task fails and the owner sees why (F49).

An agent can write a task of what it answered (`crates/runtime/src/written.rs`). When the task moves money, publishes,
writes to a real person or trades, starting it is an action that goes to the gate. That yes covers the start alone (F68).

The router is `crates/runtime/src/router/`. It is the only code that asks a model, and it knows models only
through the trait `Models` in `domain`, which `connect` fulfils. For each step it looks up the model for this
agent and kind of work, and its backup. One that may not see the data of the task is never asked, whatever
was chosen earlier. The checker reads the same data, so the same holds for its model. Before a call it holds
the agent and counts what the month has cost and what this call can cost at most. When that would pass the
limit, no call is made. The agent asks the owner through the gate for a higher limit, once for each limit and
month, and stands still. A yes changes the limit, and the agent goes on by itself. When the yes could not be
carried out, it asks again. When the owner keeps the limit, the work fails and says so. When only calls that
still go on are in the way, the agent waits for them and asks nobody. An agent whose models give no answer for more than an hour fails its task too.
None of this says anything about the work (`gave_up`), so the next try keeps what was wrong with it before, and
only checks it when all steps were done.

The owner can also set a limit a month for a provider. `connect` keeps it and gives it to the router with the model, and
`runtime` counts what was spent from `model_calls`, so nothing is stored twice. Before a call that could pass it, the agent asks the
owner to raise it, once for each limit and month, and the backup is asked when it is of another provider. Else the work waits
and looks again after ten minutes at the latest, or as soon as the limit changes. So it does when the only other model is silent. A lock for each provider keeps two agents
from taking the same rest. When the owner keeps the limit, work without another provider fails and says so.

What a model is told is in `router/mind.rs`. What others wrote is given as data beside our own words, never
among them.

What an agent may read is in `crates/runtime/src/tools/`. Each agent has a short list in `agent_tools`. A model
is told only about the tools on it, and answers that it wants to use one. The router looks at the list again,
reads the arguments into a strict type whose schema the model was given, reads, and asks the model once more with
what came of it, at most eight times in one step. A model that was silent is not asked again in that step. A step
that takes too long, meets the monthly limit or waits for another call begins again later, and what it read is read
and paid for again. A tool that is not on the list, or arguments that do not fit,
fail the work. A tool only reads: there is none that acts, and what an agent wants to do goes to the gate. A model
proves nothing by what it writes. It names a number that a tool counted in this step, and the proof is made from
what the tool said, with its source and time (R-15 to R-17). Whoever checks sees the same proof.

Once a task has seen personal data (`has_personal_data`), only models that may see such data go on with it, also
when the kind of work is marked otherwise later. What a tool brings back counts as personal.

The owner can ask an agent (`router/asking.rs`, table `answers`). A job of the kind `answer.look` asks the agent, or
the Chief, who may pass it on once to an agent of a list that the model is shown. It reads with the same tools, the same
limit and the same rule for personal data as a task, and proposes nothing. It ends in one of three ways: an answer, "nobody
knows" with a way to find out, or the reason why there is none. An answer names its sources by number, and
the source is taken from the memory or the count behind that number. One with a number in it and no source is thrown away, and the
database refuses it too (R-16). A question waits until the one before it is over. What the agent is told
about that one brings its mark for personal data along, and leaves the answer out when the agent may not read it (R-10). All who
look for one answer share the time, and pause, stop and time are looked at before every call and every read. After three tries it ends.
Before answering a question of an agent, the owner can ask that agent about it. That is an answer with a `question_id`: the agent is
told its own question and proof, the question itself is a source only for the numbers in it, and all of it counts as personal.

`crates/connect/src/fetch/` holds the one function that reads from the web, and `domain::pages` its trait. It
takes only `https` addresses of a site that is on the list of the business (`businesses.sites`), each name in full.
It looks the name up itself at the moment of connecting, and refuses when one of the machines behind it is not
public. It follows no redirect and says where the page is said to be now. A page has 20 seconds and 2 MB, and one
try of a step 40 pages, those that were refused included. What it brings back is the words of a stranger.

An agent makes up no address. A try begins at the front page of a site and opens only what a page that was read
points to, so that a stranger's page cannot make it write what it knows into an address. Which link it opens can still
tell a site a little: a page with a link for each of a thousand words could get one of them with each page. Only a site on
the list, or a page of it that a stranger can write on, could try that, and a try of a step ends after 40 pages. Of an HTML page it gets the title, the words and
the links (`fetch/words.rs`), without what is for the machine only and without signs that nobody sees. Nothing on a page is run or loaded. The tool
`public_pages` reads up to ten pages at once, and looks before each one whether everything was stopped. It counts
the pages that it looked at and those that are not there, each once, and names only the sites that answered. Each
page that was read can be a proof, and one that did not open says so. A page that takes more than two seconds to
take apart is not read, because a page can be made to take minutes.

`src/worker.rs` is the one place that hands out jobs. Tasks run beside the actions of the gate, so that a
model that thinks for minutes does not hold up what the owner approved.

A task marked as a decision uses two models: a language model returns prospects, and a
decision model picks one and says how sure it is. Below the bar it researches again, asks, or
goes to the manager, as set for that task.

Model output is untrusted input. Tool arguments are validated against a schema before
anything runs. Text read from the web, mail or a document can never trigger an action by
itself: only a `ProposedAction` through the gate can. See `docs/quality/security.md`.

**Not specified yet:** how agents build software for a new business (round 4, "Production").
The design shows progress, proof and a link to try it. It does not say what does the building.
This is researched at the start of phase 5, not guessed now.

## Connectors

One trait per capability, one adapter per vendor:

| Capability | First vendor | Used by |
| --- | --- | --- |
| Send mail, read mail | to be chosen (Q7) | Messages, trial messages, the private side |
| Read payments | Stripe | Finances, trials, failed payments |
| Outreach sequences | Instantly | Cold outreach |
| Ads | Google Ads | Paid ads |
| Social posts | Muse, Grok | Social |
| Video | Higgsfield | The private side, YouTube |
| Decisions | TypeSafe (Jev) | Any task marked as a decision |
| Broker | Alpaca | Trading, paper first |

Every adapter returns `updatedAt` with every number (R-17), checks "do not contact" before any
send (R-31), and is tested against recorded real responses, not invented ones. What each
service can and cannot do is in `integrations.md`, with the date it was checked.

## The browser

React 18, TypeScript in strict mode, built with Vite. Server state comes through a typed client
generated from the server's OpenAPI document, so a changed endpoint breaks the build, not the
user. Live changes (an agent's state, a talk line, the count of waiting questions) arrive as
server-sent events.

The design system is used as it is: `tokens.css`, `components/bundle.css` and
`components/bundle.js`, with the types in `components/index.d.ts`. The 25 approved system
additions are not in that bundle. They are built in the app, in one folder, with the class
names the frames use, so they can move into the design system later.

Every screen is built from its frame and has the states its journey lists. Each state is a
test that renders the screen with the same example data the frame shows.

## Data

- One Postgres, two schemas: `app` for the businesses and `private` for the private side, with
  separate database roles (R-12).
- Every table has `workspace_id`, although there is one workspace. Other people may be invited
  later, and adding the column later means touching every query.
- Money is whole cents and a currency. Time is UTC in the database and Europe/Helsinki on
  screen. The clock is injected, so tests can move it.
- Migrations only go forward. A change that breaks old code is split: add, move the data,
  switch the code, remove.

## Running it

- Local: `docker compose` for Postgres, `just dev` for the rest.
- CI: every push runs the checks in `docs/quality/ci-cd.md`.
- Staging and production: containers in an EU region, managed Postgres with point-in-time
  recovery. The provider is Q4 in `docs/decisions-to-confirm.md`.
- Live trading has three locks: a build flag, a server setting, and the owner's two-step
  switch. All three are off until phase 6 says otherwise.
