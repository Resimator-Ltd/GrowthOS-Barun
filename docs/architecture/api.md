# API conventions

The handoff notes in `design/journeys/` name an endpoint and a response shape for almost every
journey. They are the starting contract. Paths in the notes are written without a prefix: on
the server they live under `/api/v1`.

`design/frames.csv` has a `routes` column with the browser route of every journey.

## Rules for every endpoint

- **JSON in and out.** Field names in `camelCase`, as in the handoff notes.
- **A route has a guard.** The router takes only `Guarded::open` and `Guarded::owner`
  (`crates/api/src/routing.rs`), and the router never leaves that file. After a change to a route or
  a type, run `just client`.
- **The document can only say what the code says about itself.** `#[utoipa::path]` names the answer
  by hand, so a test over HTTP checks what is really sent. Two types with one name become one in
  the document: give each its own.
- **The document is generated.** Request and response types are Rust structs. The OpenAPI
  document is generated from them, and the TypeScript client from the document. A hand-written
  type on either side of the wire is a review finding.
- **Errors are one shape**, `application/problem+json`:
  `{ "type", "title", "detail", "action" }`. `type` is a word the app can act on. `title` says what
  happened and `action` says what to do, both in plain English ready for the screen (R-37).
  `detail` comes with the first error that needs one. Never a stack trace, an
  internal id or a secret.
- **Every figure from a tool carries `updatedAt`** (R-17). A response whose data is older than
  15 minutes says so with `"stale": true` at the top level.
- **Deny by default.** A route without an explicit guard does not compile into the router.
  Every route has one test that an unsigned request gets 401 and one that the owner gets 200.
- **Writes are idempotent.** A `POST` that acts accepts an `Idempotency-Key` header. The same
  key twice returns the first result.
- **Undo is an endpoint**, not a client trick: `POST /questions/:id/undo`,
  `POST /businesses/:id/restore`. After the window it returns a problem that says so (R-08).
- **Lists** are ordered by the server in the order the screen shows them, and take `?filter=`
  values named in the notes. Add paging when a list can pass 200 rows, with a cursor.
- **Nothing private under `/api/v1`.** The private side is served under `/api/v1/private`
  from its own module and schema (R-12).

## Live data

One stream per signed-in browser: `GET /api/v1/events` (server-sent events). Event names
follow the thing that changed: `question.created`, `question.answered`, `agent.state`,
`task.step`, `talk.line`, `stop.changed`. A payload is small and carries ids. The browser
refetches what it shows. When the server is away, the screen shows the "Connection lost" state
from the frames and says how old its data is.

Built so far: `question.created` when a question opens, with its `id`: a new one, one that
is asked again under a new id, or one that is open again after Undo. `question.answered` when it was
answered or its time is over, with its `id`. `stop.changed`
after a stop or when a team starts again, with nothing in it. `task.step` when a task or one of its
steps is somewhere else, with the `id` of the task. `agent.state` when an agent is
paused, goes on or may do something else, with its `id`. `talk.line` when an agent that looks for an answer
says what it does, or is over, with the `id` of the answer. The others come with what they are
about. An event is not kept (F47). So the stream ends when one may have been missed, and the page
opens it again and asks for everything. The server finds out within 12 seconds when it no longer hears
the database. The stream also ends within 5 seconds after the session does. Only a
page that is seen holds one, and it still asks by itself every 30 seconds, for a stream that breaks
without a word.

## The endpoints of phase 1

Taken from the journeys "Inbox", "One question", "Overview" and "Settings and the emergency
stop".

| Method and path | Purpose |
| --- | --- |
| `POST /auth/link` | Send a sign-in link. Always the same answer and the same cost (D10, Q10): the mail goes out after the answer. |
| `POST /auth/session` | Exchange a link token for a session cookie. |
| `DELETE /auth/session` | Sign out. |
| `GET /overview` | Money, key numbers, decisions, businesses, agenda, to-dos, activity, suggestions. |
| `GET /questions` | Everything the inbox shows, see below. The page filters by itself, because each filter shows its count. |
| `GET /questions/:id` | One question with recommendation, why, proof, cost, what happens with no answer, plan, history and talk. |
| `POST /questions/:id/answer` | `{ choice, always }`. Returns the answered question with `undoUntil`. |
| `POST /questions/:id/undo` | Takes the answer back inside the window. |
| `GET /questions/:id/ask` | `{ talk }`: what the owner asked about it before answering, or null. |
| `POST /questions/:id/ask` | `{ text }`: asks whoever asked, and answers nothing. Answers with the talk as it is then, and the rest comes as `talk.line`. A question that is over takes none (409). |
| `GET /ask` | Whom the owner can ask, the Chief apart, and the last five questions. |
| `POST /ask` | `{ text, to, after }`: asks one agent, or whoever knows best when `to` is null. `after` is the answer that the owner asks more about, or null. Answers with the talk as it is then. |
| `POST /ask/:id/task` | Whoever gave this answer writes a task of it. Answers with the talk as it is then, whose `task` says how it stands (writing, failed, asked, agreed, stopped, started, over). Pressed again it goes on with the same one, unless nothing came of it. Anything that is no answer has none (404). |
| `GET /ask/:id` | One question with its steps, its answer and its sources, after the last ones before it in the same talk, 20 in all. |
| `GET /memory` | What the company knows and the rules that count, the newest first, with its source and who uses it, the pairs that disagree, and what was deleted and can still come back. |
| `PATCH /memory/:id` | `{ text }`. Other words; the old ones are kept. Not for a rule. Like every change here it answers with the whole page. |
| `DELETE /memory/:id`, `POST /memory/:id/restore` | Deletes it for the agents at once, and brings it back for seven days (R-08). After that `undo-over`. A rule of "Always do this" (`isRule`) ends at once, and comes back only as a note (F33). |
| `POST /memory/:id/right`, `POST /memory/:id/both-right` | `{ other }`. Settles two that disagree: the first deletes the other one, the second keeps both. `memory-changed` when they do not disagree any more or one is gone. |
| `POST /tasks/:id/lesson` | `{ text, who }`, where `who` is `agent`, `business` or `role`. Answers with who follows it. |
| `GET /map` | The city as a list: production, industries, businesses without one and headquarters, with what waits for the owner and who is at a task now. `working` counts the agents that are not stopped or paused; one that finishes a step still works, as in `/stop-all`. A business has a `health` or a `line` of null until something measured or somebody wrote it. The page of an industry is made of it too |
| `GET /businesses/:id/plan` | One business: how it goes, its goal, and for each team its goal, its work of today, and the last three things that went well and wrong. `reached` is null until something measured the goal. A win names its task. `now` says who does what, what the owner decided last and since when it is paused. |
| `POST /businesses/:id/pause`, `/resume` | Its agents finish the step that they are at and begin no other, and no shared team begins anything for it. What was approved still happens. `resume` names the pause that the owner saw (`pausedAt`), so it ends no newer one: `paused-again`. Both answer with the whole page. |
| `PUT /businesses/:id/focus`, `POST /businesses/:id/focus/undo` | `{ text }`, at most 500 letters, and `{ focus }`, the id of the one that the owner saw. The undo works for 10 minutes: `undo-over` after that, `focus-changed` when another one counts. Both answer with the whole page |
| `PUT /businesses/:id/goal` | `{ text, target }`. The goal of the whole business. The old one is kept. Answers with the whole page. |
| `GET /agents/chart` | Who reports to whom: headquarters, auditors, shared teams and businesses, each agent once. A unit's `reportsTo` is null when that is the owner, and `mixed` is true when they report to different people. |
| `GET /agents/:id` | One agent: what it does now, its latest tasks, what it may do alone, who checks its work, see below. |
| `GET /access` | Who provides the models, whether they are connected, where they run and when they last answered, which others can be connected, what the AI cost this month by group beside the sum of the agents' limits, and what one finished task cost this month and last. For a provider with a limit also how it stands to it, the open question about it, and how many agents have a backup elsewhere. Null when none was finished. |
| `POST /access/providers` | Connects a provider, `{ name, key, limitCents }`. The key is tried at the provider before anything is kept, and is in no answer. It is the yes itself and stands in the log (F74). 422 says why a key was not taken, 409 that the provider has one already. Gives the whole page. |
| `PUT /access/providers/{id}/key` | Another key for a connected provider, `{ key }`. It is tried first, and only then takes the place of the old one, which is deleted (F84). 422 says why it was not taken, and the old one stays. 404 for one without a key. Gives the whole page. |
| `PUT /access/providers/{id}/limit` | Sets what a provider may cost in a month, `{ limitCents }`, in the currency of its models. It is the yes itself and stands in the log (F74). A whole amount above 0. Gives the whole page. |
| `GET /models` | Every model with who runs it, what it does and costs this month, the providers, and which model does which work. Costs are lists of `{ millionths, currency }`, in millionths of a cent. `quietSince` is null when the last call was answered. |
| `GET /agents/:id/models` | The models of one agent by the kind of work, and all that it could have, each with `refused` when it may not do this work. `choice` names what is shown. |
| `PUT /agents/:id/models`, `POST /agents/:id/models/undo` | `{ choice, model, backup }` takes other models from the next task on, and `{ choice }` takes that back for ten minutes (`undo-over`). `models-changed` when another choice counts since, `model-refused` for R-20. |
| `PATCH /agents/:id` | `{ permission }`: suggest, ask, report or act. It counts from the next step, and is in the log. |
| `POST /agents/:id/pause` | No new step begins. A second time changes nothing. |
| `POST /agents/:id/resume` | `{ pausedAt }`: the agent goes on. It ends only that pause, so a start that comes late ends no newer one. |
| `GET /tasks/:id` | One task: why, its steps, its proof, who works on it and who checks, what it cost, see below. |
| `POST /tasks/:id/send-back` | `{ text, round }`: finished work goes back, with what should change. The agent begins again when the Undo is over. |
| `POST /tasks/:id/undo-send-back` | `{ round }`: takes that back, until the agent begins. |
| `POST /tasks/:id/try-again` | `{ round }`: another try after it failed. |
| `GET /settings`, `PATCH /settings` | The look, the language, and the address that is signed in. A change works at once. |
| `GET /stop-all` | `{ stopped, of, stoppedAt, teams }`: how many agents stand still, of how many, since when, and for each team `{ id, name, agents, stopped }`. An agent that still finishes something is not counted in `stopped`, and none is until the server is sure that nothing is just being started. |
| `POST /stop-all` | `{ confirm: true }`. From this moment the server refuses every agent action (R-09), also when the page is closed before the answer, once the server knows who asks. Answers like `GET /stop-all`. |
| `POST /teams/:id/start` | `{ stoppedAt }`: start one team again. It lifts only that stop, so a start that comes late cannot lift a newer one. Answers like `GET /stop-all`. |
| `GET /events` | The live stream. |

### What one agent needs

Built in step 2.7, from the notes of `R2-Agent`. Models, lessons and costs come with their steps.

- `state` is the first of these that is true: `paused` (by the owner, this agent or its whole business), `stopped` (by the emergency
  stop), `waiting` (there is a `question` that the owner can answer now), `stuck` (its last task failed and
  nothing came after it), `working`, `idle`.
- `task` is what it does or checks at this moment, or else the last one that it has not finished. It is there
  also while the agent is paused or waits. What a shared team began for a business that is paused now is not that task.
- One of the latest `tasks` is `still` when nobody goes on with it, because its agent or its business is stopped or paused, or before a check its checker.
- `pausedAt` is there when this agent was paused alone, and `businessPaused` is true when its business is paused.
- `tasksWithProof` counts the tasks done since the month began in Helsinki.

### What one task needs

Built in step 2.6, from the notes of `R2-Task`.

- `round` counts the tries. What the owner says names the try that the page showed. When the task has moved
  on since, the answer is a problem of the type `task-changed`, and nothing happened.
- `failed` says why, and is null unless `state` is `failed`. `sentBack` is there until the work is done, so also while the
  agent works on it again. `canUndo` in it is false when there is nothing to take back: the checker sent
  it back, or the agent has begun.
- `proof` is that of this try. A number has `source` and `updatedAt` (R-16, R-17).
- `state` is `waiting` only when `question` names one that the owner can answer now. An agent that waits
  for anything else is `running` for the page.
- `cost.minutes` counts the time in which an agent was at it, and nothing else. `cost.ai` is the sum of
  the calls of models for this task, also those of the checker, rounded up to a cent.
- `question` is what the current step asks, or the question about the monthly limit of whoever is next at
  the task (R-26).
- Every answer to a `POST` is the task as it is then.

### What the inbox needs

Built into the page in step 1.7, from the notes of `R1-Inbox`. Step 1.6 makes the server send it.

```
GET /questions → {
  open:          [{ id, filter: money | start | access | null, about, agent: { name, role, face | null },
                    question, why, yes, no, askedAt, expiresAt | null, ifNoAnswer, earlier | null }],
  expired:       [{ id, about, expiredAt, text, earlier | null }],
  answeredToday: [{ id, about, short, text, answeredAt, undoUntil }],
  rules:         how many answers are kept as rules
}
about = { business: id | null, name, note, health: Good | Watch | Act | null }
```

- `open` comes in the order of the page: "No deadline" first, then by `expiresAt`, then by `askedAt`.
  Questions of one business stand together, at the place of the first of them.
- `about` is a business, with its stage or industry in `note`, or a place such as the idea factory.
- `ifNoAnswer` goes on after "With no answer," or "With no answer by 12:00,", so it starts like the
  middle of a sentence and ends with a full stop.
- `health` is null until something measured it, and `note` is empty when nothing is known.
- `text` says what was decided and what happens now: "Ad budget raised to €600. Clara starts at 11:00."
  `short` is the same in a few words, without a full stop, for the toast and "Answered today". The agent
  writes both before the answer. It names no time: the server adds "Clara starts at 11:00." when the
  question said when it starts, with the time at which it really does. When they turned out to be untrue, for example because the action
  failed, the server says that instead.
- `POST /questions/:id/answer` returns one of `answeredToday`. `POST /questions/:id/undo` returns the
  whole inbox as it is then.
- `earlier` is null, except when a yes was carried out and then undone, and it is not certain that it is
  gone. Then it says so in whole sentences: it is not taken back yet, nobody knows if that worked, or it
  is still done. So a page may say "Undone. The ad budget is €450 again" only when `earlier` is null in
  the answer to the Undo, for the question in `open`, or in `expired` when its time ran out. The page of the question has the same words in `lastTime`.
- An answer or an Undo that comes too late, or twice, gets a problem. The page then asks for the inbox
  and believes it. Its `type` says why: `not-found` (the agent asked again since), `already-answered`, `question-expired`, `question-changed`,
  `agents-stopped`, `not-answered`, `undo-over` or `cannot-be-taken-back`.
- `expired` holds the last day. `answeredToday` holds the day in Helsinki, newest first, and also what
  can still be undone: an answer from 23:55 keeps its Undo after midnight (R-08).

### What Overview needs in its first slice

Built into the page in step 1.10, from the notes of `R1-Overview`. The questions come from the inbox. The
rest of `GET /overview` comes with the phases that have the data.

```
GET /overview → { businesses: how many, agentsWorking: how many, chief: { name, role, face | null } | null }
```

- `businesses` leaves out the dropped ones. `agentsWorking` leaves out paused agents, those of a paused or
  dropped business, and after an emergency stop those of every team that was not started again. One that waits for its next task counts.
- The parts of a first day show only while `businesses` is 0.
- `chief` is the agent with the role Chief at headquarters, and null until there is one that is not
  paused.

### What one question needs

Built into the page in step 1.8, from the notes of `R1-Question`.

```
GET /questions/:id → {
  id, about, agent, question, recommendation, yes, no, why, cost, ifNoAnswer, askedAt, expiresAt | null,
  proof:    [{ label, url, updatedAt }],
  plan:     [{ text, who, state: done | doing | next }],
  lastTime: a sentence about the same question before | null,
  always:   what "Always do this" would allow | null when it may not be offered (R-05),
  answered: one of answeredToday with { choice, always } | null, also when it is older than today,
  expired:  { at, text } | null
}
POST /questions/:id/answer { choice: yes | no, always?: true }
```

- `always` is only ever sent with a yes, and only when the server offered it. The server refuses it
  otherwise, whatever the page sends (R-05).
- An id that does not exist is a 404, and the page opens the inbox. So is one that was asked again: the
  inbox has the new one.
- The first line of the plan is what a yes itself starts, so `state` follows that action. The lines
  after it stay `next` until the tasks of phase 2 know better.
- A `url` of a proof begins with `https://`, or the page shows no link.

## Versioning

`/api/v1` is the only version until there is a second client. A breaking change inside it is
done by adding the new field or endpoint, moving the app, then removing the old one, each in
its own pull request.
