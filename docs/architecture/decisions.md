# Decisions

Each entry is a choice that is hard to reverse, would surprise a reader, and was a real
trade-off. Status is **Proposed** until the owner confirms it in
`docs/decisions-to-confirm.md`, then **Accepted** with the date. Change a decision by adding a
new entry that replaces the old one, never by editing history.

Given by the owner and not open: a Rust backend, Postgres, React with TypeScript, test-first,
QA, security and CI/CD from the start.

## D1. One program and one database

**Status:** Accepted by the owner on 26 December 2026 (Q2).
**Choice:** A modular monolith. One Rust binary with an `api` mode and a `worker` mode, one
Postgres.
**Why:** There is one user and one developer. The hard part is correctness of approvals, not
load. Separate services would add deployment, network failure and versioning between them, and
buy nothing yet.
**Cost:** Modules must keep their borders by discipline: one owner per table, and no reading
another module's tables. A test checks it.
**Revisit when:** one module needs to scale or deploy on its own schedule.

## D2. Postgres is also the queue and the event log

**Status:** Accepted by the owner on 26 December 2026 (Q2).
**Choice:** Jobs are rows taken with `FOR UPDATE SKIP LOCKED`, with a lease, retries with
backoff and an idempotency key. Events go to an outbox table and reach the browser as
server-sent events through `LISTEN`/`NOTIFY`.
**Working choice since 28 December 2026, not confirmed by the owner:** there is no outbox table until
something needs it (F47).
**Why:** A job and the data it changes commit in one transaction, so an approval and its
execution cannot drift apart. One thing to run, back up and reason about.
**Cost:** Not built for thousands of jobs a second. This product has tens a minute.
**Revisit when:** queue wait time is measured as a problem.

## D3. Approvals are types, not checks

**Status:** Accepted by the owner on 26 December 2026 (Q3).
**Choice:** Only the `gate` crate can construct `Approved<A>`. Every side-effecting connector
function takes it as an argument.
**Why:** The owner's main complaint about earlier tools was agents acting without asking. A
check someone must remember to call can be forgotten. A missing argument cannot. This makes
rule R-04 a property of the compiler.
**Cost:** Connectors are a little more verbose, and tests need a test-only way to make an
approval. That way lives behind a feature flag that production builds do not enable, and a CI
step proves the release binary was built without it.

## D4. Secrets are write-only

**Status:** Proposed. Not asked as a question. It stands unless the owner objects.
**Choice:** A `secrets` table with envelope encryption: each value is encrypted with its own
data key, and data keys are wrapped by a master key that lives outside the database. Values
are held in a type that cannot be printed, logged or serialised. No endpoint returns one.
**Why:** Rule R-19, and the fact that agents and model providers see what the server sees.
**Cost:** A lost master key loses every connection. It is backed up apart from the database.
**The master key** is in a file outside the database that only the program may read, named by
`GROWTHOS_MASTER_KEY_FILE` (F70). `docs/architecture/overview.md` says how it is made and changed.

## D5. REST with a generated client, events for live data

**Status:** Proposed. Not asked as a question. It stands unless the owner objects.
**Choice:** JSON over HTTP under `/api/v1`. The OpenAPI document is generated from the Rust
types. The TypeScript client is generated from that document and committed. CI fails when the
committed client differs from a fresh one. Live data is server-sent events.
**Why:** The handoff notes already describe the endpoints as resources. One source for the
shape of every response removes a whole class of "the screen expected a string" bugs. Events
only flow one way, so a full socket is not needed.
**Cost:** A code generation step. Calls with voice or video need more than events and are
decided in phase 8.

## D6. The design system is used as shipped

**Status:** Accepted by the owner on 26 December 2026 (Q8). Proved by step 0.4 on 27 December 2026.
**Choice:** Vendor `tokens.css`, `bundle.css` and `bundle.js` (design system version
`1798307564-7fa1`, with the galaxy logo) into `frontend/vendor/growthos`
and wrap them in a small typed module. React 18, because the bundle is built for it. The 25
system additions are built in the app under `frontend/src/additions/`.
**Why:** The frames were made with these exact components. Rebuilding 81 components would
cost weeks and drift from the design.
**Cost:** The bundle is compiled code without its source, and it expects React as a global.
If it will not load under Vite, in tests or with strict types, the fallback is to ask the
owner for the component source from the design system artifact.
**Proved:** the bundle runs in a unit test without a browser, in a production build and in a
browser. The full previews of four components were drawn in the app and compared with the design
system's own, by day and by night, counting every pixel that differed at all. Three of the eight
pictures are identical. The worst of the rest differs in 332 of 454,464 pixels, each by at most 42
steps of 255 (`docs/evidence/step-0.4-design-system.png`). The type check refuses a prop that does not
exist.

## D7. One workspace now, a workspace id everywhere

**Status:** Accepted by the owner on 26 December 2026 (Q14).
**Choice:** Every table has `workspace_id`. Every query takes it. There is one workspace and
one member, the owner.
**Why:** The brief says other people may be invited later. The column costs almost nothing
today and a great deal to add afterwards.
**Cost:** A little noise in every query.

**Enforced by:** Postgres, see D13.

## D8. The private side is a separate schema with its own database role

**Status:** Accepted by the owner on 26 December 2026 (Q14).
**Choice:** Tables for the private side live in a `private` schema. Code for the businesses
connects with a role that has no rights there.
**Why:** Rule R-12 says nothing private may appear in the business numbers or the morning
call. A rule enforced by the database survives a careless join.
**Cost:** Two connection pools. Reports that span both are impossible by design, which is the
point.

## D9. Agents run in our own loop

**Status:** Accepted by the owner on 26 December 2026 (Q2).
**Choice:** The agent runtime is Rust code that calls model providers through one router, with
every step saved to Postgres. No agent framework.
**Why:** The product's value is in what agents may do, what they must prove and what they
cost. Those are our rules, and a framework would put them in someone else's code. The loop
itself is small.
**Cost:** We write tool calling, retries and streaming for each provider. The router hides it
behind one trait and is tested with a provider that answers from a script.
**Not decided:** how agents write and ship software for a new business. See phase 5 in
`plans/roadmap.md`.

## D10. Sign-in without a password

**Status:** Accepted by the owner on 26 December 2026 (Q10).
**Choice:** A link by email, then a passkey. A session is a random id in an `HttpOnly`,
`Secure`, `SameSite=Strict` cookie, stored hashed in the database.
**Why:** The frames show it. There is one user, and a password is the weakest part of most
systems.
**Settled (Q10):** every address gets the same answer and the "Check your email" screen. The
error at the field is only for text that is not an email address. The two new lines of copy
are in `docs/decisions-to-confirm.md` under Q10 and are approved.

**How it is built (step 0.5):** the token is in the link after a `#`, so it reaches no server log and
no other site. The page sends it when the owner presses the button. Links and sessions are kept as
SHA-256 hashes. The cookie is named `__Host-session`, which makes the browser refuse it unless it is
secure and for this host alone. One place gets 10 tries in 15 minutes
and 20 in a day, and the owner at most 5 links at a time. Which place it is comes from the proxy of
the host, and only from a proxy that `GROWTHOS_TRUSTED_PROXIES` names. Without that setting the api
does not start on a public address, because every visitor would look the same and a stranger could
use up the owner's tries.
Mail goes out by SMTP, so the mail service can change without a change in the code.
**Timing (27 December 2026, F2):** the email link comes in phase 0 and the passkey in phase 1.
Since 28 December 2026 the passkey waits for the host and a drawn screen. This is a working choice
the owner has not confirmed (F18).

## D11. Copy lives in one catalogue

**Status:** Accepted by the owner on 26 December 2026 (Q15).
**Choice:** Every word on screen comes from a typed message catalogue, `messages/en.ts`, from
the first screen.
**Why:** Rules R-37 and R-38 can then be checked by a test over one file. Settings already has
a language choice, and adding a second language later is then a new file.
**Cost:** One more step when adding a screen.

## D12. Test at the seams, with a real database

**Status:** Proposed. Not asked as a question. It stands unless the owner objects.
**Choice:** Pure rules are unit tested. Everything that touches the database runs against a
real Postgres in tests. Connectors are tested against recorded real responses. Each screen
state is a test with the frame's example data. The five journeys in the brief each get one
end-to-end test.
**Why:** Bugs in this kind of product sit between our code and something we do not control.
Mocks only prove that our code agrees with our own assumptions.
**Cost:** Tests need Postgres to run. CI and `just test` start it.

## D13. Postgres keeps workspaces apart

**Status:** Proposed on 27 December 2026 by the coordinator, in step 0.2. It follows from D7 and
stands unless the owner objects.
**Choice:** Every table in `app` has row-level security. All work starts with `Store::begin`, which
takes a workspace, switches to a role that owns nothing, and tells Postgres which workspace the
transaction is for. No other function of the store gives a connection.
**Why:** D7 says every query takes the workspace. A person or an agent can forget that in one query
out of hundreds. Then Postgres returns nothing from another workspace, in place of everything.
**Cost:** Each piece of work is a transaction with a few small extra commands: two at the start, one
before the commit, and one that clears the connection afterwards. A new table needs its
guard, and a test that looks at every table fails without it. A foreign key must name the workspace
too, because Postgres checks keys past the guard.
**Not covered:** SQL that gets around it, with `reset role` or by ending the transaction by hand. The
guard is against mistakes. Text from outside must still never become SQL. One thing does show across
workspaces: an email address is unique in all of them, so adding one that exists elsewhere fails.
**Needs from the server:** a login that may create roles, or the role `growthos_app` made beforehand
and granted to it. The first migration refuses that role when it could pass the guard.
