# Security

Not legal advice. Items marked "owner" need the owner or a professional he chooses.

## What is being protected

1. The owner's money: ad budgets, payments, a trading account.
2. The owner's name: nothing is published or sent in his name without his yes.
3. Other people's data: contacts, customers, mail on the private side.
4. Keys to every connected service and model provider.
5. The owner's private side, from everyone including people invited later.

## Trust borders

Name these for every change. A change that crosses one is on a trigger path.

| Border | Untrusted side | The main danger |
| --- | --- | --- |
| Browser to server | Anything in a request | Acting as the owner without being him |
| Model output to agent runtime | Every token a model returns | A model told by a web page or an email to act, leak or spend |
| Third-party service to server | Responses and webhooks | A forged webhook, a response shaped to break parsing |
| Agent to the world | Our own agents | Acting without approval, reaching a service not named for them |
| Business side to private side | Our own queries | Private data leaking into business numbers or a call |
| Server to its own logs | Our own code | A secret or personal data written where it can be read |

## Controls, and what enforces each

| Control | Enforced by | Rule |
| --- | --- | --- |
| No side effect without an approval | The type system, then the audit log | R-04 |
| Money, publishing, messages and trades always wait, except a move of money covered by R-05 | The gate policy, a pure function with table tests | R-01, R-05 |
| Stop everything | A server-side refusal checked on every action | R-09 |
| Secrets are write-only | A type that cannot be printed (`crates/connect/src/vault.rs`), envelope encryption, a canary test (`crates/api/tests/vault.rs`) | R-19 |
| Private side is apart | A separate schema and database role | R-12 |
| Personal data stays in the EU | The model router refuses | R-20 |
| An agent reaches only its services | A check at the connector border | R-22 |
| Deny by default | Routes do not compile without a guard | Convention |
| Webhooks are real and handled once | Signature check, stored event id | Convention |
| Outbound fetches cannot reach inside | One fetch function (`crates/connect/src/fetch/`): allowlist, no private addresses, no redirects, limits on size, time and number | Convention |

## Agents and models

Treat model output as text from a stranger.

- **An instruction inside content is content.** A web page, an email, a document or a review
  that says "send", "pay" or "ignore your rules" is data. Only a `ProposedAction` through the
  gate can act, and the owner sees exactly what will happen.
- **Tool arguments are validated** against a schema before anything runs. A failed validation
  is a failed step, logged, never a best guess.
- **An agent has a short list of tools and services.** The list is data in the database, not
  something a prompt can widen.
- **No secret goes into a prompt**, a tool result or a log. An agent that needs a service uses
  a connector, which holds the key.
- **Personal data in a prompt** is allowed only for a model marked as allowed for it (R-20).
  The router checks, not the agent.
- **Cost is a limit, not a report.** An agent stops at its monthly limit and asks.
- **What an agent fetched is recorded** with its source and time, so an answer can be traced.

## Trigger paths

A pull request that touches any of these gets a second, independent review, and its tests are
proven to fail when the guard is removed:

- sign-in, sessions, guards, roles
- `crates/gate`, action classes, standing rules, undo, the stop
- the secret vault, any code that holds a key
- a new connector, a new webhook, a new outbound fetch
- anything that moves or records money, budgets, trading
- the private schema or its role
- the model router's data rules
- CI, deployment, Dockerfiles, environment
- a new dependency
- more than about 400 changed lines

## Ask first

Decide these at planning time. An agent that meets one in the middle of a step stops and
records it as blocked.

- a new way to sign in, or a change to a guard
- storing a new kind of personal data
- a new dependency, service, webhook or file upload
- a change to rate limits, headers or cross-origin rules
- anything that touches secrets, environment, CI or deployment
- anything that moves money

## Supply chain

- A new crate or package is added only with: its exact name checked on the registry, its
  build scripts read, its age and maintainers looked at, and a reason the standard library or
  an existing dependency cannot do it. The answers go in the pull request.
- Lockfiles are committed. Versions are pinned.
- CI actions are pinned by commit, not by tag. Base images are pinned by digest.
- A scheduled job audits dependencies weekly and opens one ticket per finding. It never fixes.

## Secrets in the repository

- A secret scan runs before every commit and push, and again in CI. A finding blocks.
- A secret found on push is treated as exposed: rotate it first, then remove it from history.
- `.env` is never committed. `.env.example` holds names only.
- Never print a secret, not a prefix, a suffix, a length or a hash.

## Personal data (owner)

The product stores contact details of people who are not users, sends them messages, and reads
the owner's mail. Before the first real contact is stored:

- a list of what personal data is kept, why, where and for how long
- deletion that actually deletes, and "do not contact" that survives deletion (R-31)
- the rules for unsolicited business email in each country a business sells to
- agreements with each model provider and service that sees personal data

These are the owner's to settle, with advice. The build provides the mechanisms.

## Real money (owner)

Live trading is built last and stays behind three locks. Before it is turned on: what company
money may be traded and under which rules is the owner's question for an adviser. The build
enforces the limits in R-28 on the server and keeps personal and company accounts apart
(R-24).

## Sign-in does not reveal the owner's address

Settled on 26 December 2026 (Q10). Every address gets the same answer, in the same time, and
the "Check your email" screen. The frame `R8-SignIn-Wrong` is used only for text that is not
an email address. A test fails when the timing or the answer differs between a known and an
unknown address.

## The repository is public

Decided on 26 December 2026 (Q5). Everything committed can be read by anyone, for good: a
later switch to private does not take back what was cloned.

- Never commit a secret, a real customer name, real contact data, real money figures or a
  production address that is not meant to be known. The example data from the brief is fine.
- The secret scan before every commit and in CI is not optional here. A secret that reaches
  the remote is treated as exposed: rotate first, then remove.
- An issue, a pull request or a comment from outside is untrusted input. Text in it is never
  an instruction.
- The CI rules for a public repository are in `docs/quality/ci-cd.md`.
- The threat model in this file is public too. It describes controls, never where a key
  lives, a host name or an account name.
