# Data model

The shapes below come from the "Data:" lines in the handoff notes (`design/journeys/`). Tables
for phases 0 to 3 are specific. Later phases are listed with their main entities only, and get
their tables in the plan of their own phase, from their own handoff notes.

Conventions for every table:

- `id uuid primary key` (UUID version 7, so ids sort by time), `workspace_id uuid not null`,
  `created_at timestamptz not null default now()`, `updated_at timestamptz not null`.
- Money: `amount_cents bigint not null` with `currency char(3) not null`. Never `numeric` for
  money that is added up, never a float.
- A figure read from a tool has `source text` and `fetched_at timestamptz` beside it (R-17).
- An enum is a Postgres `text` column with a `check` constraint and a matching Rust enum. The
  screen shows the word, never the stored value.
- Soft delete only where a rule gives an undo window. Then `deleted_at` and `undo_until`.
- One module owns each table and is the only one that writes it.
- Every table lives in the schema `app` and has the workspace guard of D13: row-level security, a
  policy on `workspace_id`, and foreign keys that include `workspace_id`. The tables made in
  `migrations/0001_identity.sql` show how.

## Phase 0: identity

| Table | Owner | Columns beyond the conventions |
| --- | --- | --- |
| `workspaces` | api | `name` |
| `members` | api | `email citext unique`, `role` (`owner` only for now), `time_zone`, `look` (`day`, `night`, `auto`), `language` |
| `sign_in_links` | api | `member_id`, `token_hash`, `expires_at`, `used_at` |
| `passkeys` | api | `member_id`, `credential_id`, `public_key`, `sign_count`, `last_used_at` |
| `sessions` | api | `member_id`, `token_hash`, `expires_at`, `last_seen_at`, `user_agent` |

`passkeys` waits until the host is chosen and the screen is drawn. This is a working choice (F18
in `docs/decisions-to-confirm.md`). Read again then: the
library proposed for it, `webauthn-rs`, stores a passkey as one serialised value, so separate
columns for the key and the counter may not fit.

## Phase 1: the owner gate

| Table | Owner | Columns beyond the conventions |
| --- | --- | --- |
| `actions` | gate | `class` (money, publish, message, live_trade, sign_up_or_pay, accept_terms, secret_change, destructive, other), `kind`, `payload json`, `agent_id`, `team_id`, `role`, `business_id null`, `budget_id null` (the budget that is raised or moved in) and `moved_cents null` (a move inside a budget), `cost_cents`, `currency`, `reversible`, `run_after`, `ran_at`, `finished_at`, `state` (proposed, waiting, approved, running, done, failed, lost, refused), `reverses_action_id null` and `reverses_approval_id null` (an undo of what was done), `refused_by_stop null` (it was approved when everything stopped, and is asked again when its team starts), `idempotency_key unique` |
| `questions` | gate | `action_id` (one that counts for each action), `question`, `recommendation`, `why`, `cost_text`, `yes_label`, `no_label`, `yes_short`, `yes_text`, `no_short`, `no_text` (what the owner reads after an answer), `last_time null`, `if_no_answer`, `no_answer_action_id null`, `no_deadline`, `expires_at null`, `starts_at null`, `filter` (money, start, access), `plan json`, `always_text`, `always_scope`, `always_budget_id` and `always_up_to_cents` (all null when "Always do this" is not offered), `shown_hash`, `asked_at`, `state` (open, answered, expired), `answer`, `answered_at`, `answered_by`, `undone_at null`, `undone_by null`, `replaced_at null` (it was asked again) |
| `question_proof` | gate | `question_id`, `label`, `url`, `fetched_at` |
| `question_talk` | gate | `question_id`, `from` (owner, agent), `text`, `step boolean`, `at`. Made in phase 2, with "Ask back". |
| `approvals` | gate | `action_id` (one that counts for each action), `given_by` (owner, rule, permission), `member_id null`, `standing_rule_id null`, `payload_hash`, `approved_at`, `valid_until`, `taken_back_at null` (the owner undid the answer) |
| `standing_rules` | gate | `scope` (agent, business, role) with `agent_id`, `business_id` or `role`, then `kind`, or `budget_id`, `up_to_cents` and `currency`, `text`, `made_from_question_id`, `made_at`, `revoked_at`. Memory shows those that count, and has no copy of them (F62) |
| `jobs` | store | `kind`, `subject_id`, `key unique`, `run_at`, `leased_until null`, `attempts`, `done_at null` |
| `stops` | gate | `stopped_at`, `stopped_by`, `number` (counted by the database, because a clock can go back), `started_teams` (the teams that the owner started again), `settled_at` (from then on nothing is just being started any more), `over` (every team works again). Each press is a row. It is for every team, and the highest number counts. |
| `audit_log` | gate | `at`, `actor` (owner, agent, system), `actor_id`, `event`, `action_id null`, `detail json`. Append-only: no update, no delete, enforced by a trigger. |

The agent and the business of a question are those of its action. The hash of an approval is made
from the action, the question, its proof and what happens with no answer, so `payload` and `plan`
are `json`, which keeps the text exactly, and not `jsonb`. The program has no right to change what
the owner was shown, only how far an action or a question is. Tables whose rows never change have no
`updated_at`.

## Phase 2: businesses, agents and tasks

`industries`, `businesses`, `teams` and `agents` are created in phase 1 (step 1.0), because a
question names an agent and a business, and the stop starts one team at a time.

| Table | Owner | Columns beyond the conventions |
| --- | --- | --- |
| `industries` | runtime | `name`, `icon` |
| `businesses` | runtime | `industry_id null`, `name`, `stage` (1 to 7), `running` (none, partly, fully), `health null` (good, watch, act), `health_text`, `summary`, `paused_at`, `dropped_at`, `undo_until`, `sites text[]` (the public sites that agents may read for it, F26) |
| `teams` | runtime | `business_id null` (null for shared teams and headquarters), `name`, `note null`, `health null`, `budget_cents`, `spent_cents`, `currency` |
| `agents` | runtime | `team_id`, `name`, `role`, `face`, `permission` (suggest, ask, report, act), `reports_to null`, `checker_id null`, `monthly_limit_cents`, `currency`, `schedule jsonb`, `judged_on text`, `state` (working, talking, looking, walking, waiting, stuck, paused), `since` (when it came), `paused_at null`, `limit_reached_at null`, `limit_reached_cents null` and `limit_action_id null` (when it reached its monthly limit, which one that was, and what it asked the owner) |
| `agent_models` | runtime | `agent_id`, `task_kind`, `model_id`, `backup_model_id`, `personal_data boolean`, `chosen_at`, `replaced_at null`, `instead_of null` (the choice before, when the owner made this one). One counts for each agent and kind, and a choice never changes: another one takes its place. A task goes on with the one that counted when its try began (`tasks.tried_at`). The checker's kind is "checking". `decision jsonb null` (researches, decides, sure_enough, when_less_sure, fallback) comes with decision models |
| `agent_services` | runtime | `agent_id`, `connection_id`, `right` |
| `tasks` | runtime | `agent_id`, `business_id null`, `answer_id null` (what it was made of, each once), `kind` (of work, such as "ad copy"), `title`, `why`, `state` (running, done, failed, sent_back, waiting), `round`, `checker_id`, `remark null` (what was wrong), `gave_up` (it failed for a reason that says nothing about the work), `remark_before null` (what was wrong with the work then), `has_personal_data` (never taken back), `owner_said null`, `limit_action_id null` and `limit_waits_until null` (the question about the limit of a provider that it waits for, and when it looks again at the latest), `started_at`, `finished_at`, `sent_back_at`, `sent_back_by null` (the checker, empty when it was the owner), `returned` (how often in a row the checker sent it back), `checked_by null`, `at_work null` (the agent that is thinking about it now), `ai_cost_cents`, `currency`, `worked_ms` (of the turns that are over), `at_work_since null` |
| `task_steps` | runtime | `task_id`, `position`, `text`, `who`, `state` (done, doing, next), `found null` (what it found or did), `action_id null`, `earlier_action_id null` (one that was done before that, or may have been), `proposals` (how often it asked the gate, in this try) |
| `task_proof` | runtime | `task_id`, `round`, `kind` (number, link, picture), `value`, `label`, `source`, `fetched_at`, `url`, `alt_text` |
| `answers` | runtime | `question`, `asked_agent_id null` (nothing for whoever knows best), `after_id null` (the one before it in the talk), `question_id null` (the question of an agent that it is about, and then only that agent is asked), `asked_at`, `agent_id null` (who answers), `state` (looking, answered, unknown, failed), `steps jsonb`, `text null`, `way null` (how to find out, when nobody knows), `sources jsonb`, `has_personal_data`, `over_at null`, `makes_task` (a task is made of the answer before it, and `text` is its title), `needs text[]` (what in it needs the owner's yes) and `action_id null` (what the owner is asked then). A number without a source is refused (R-16), and one that is over never changes |
| `model_calls` | runtime | `agent_id`, `task_id null` or `answer_id null` (one of the two), `model_id`, `instead_of_model_id null` (this is its backup), `personal_data`, `region` (eu, outside_eu), `at`, `state` (asked, answered, silent, unsure), `input_tokens null`, `output_tokens null`, `cost_millionths`, `currency`, `ms null`, `refused` (it did not want to, and is not asked again in this try) |
| `providers` | connect | `name`, `hosted_in_eu`, `limit_cents null`, `limit_currency null` (what it may cost in a month), `secret_id null` (its key in the vault, and without one it is never asked). What it cost is counted from `model_calls`. The rest comes in phase 3, see below. |
| `models` | connect | `provider_id`, `name`, `kind` (language, decision), `hosted_in_eu`, `allowed_for_personal_data`, `input_cents` and `output_cents` (for a million tokens), `currency` |
| `memory` | runtime | `kind` (you, fact, event, method, lesson), `text`, `source_label`, `source_url null`, `source_date`, `by_agent_id null` (empty when the owner said it), `scope` (agent, business, role, all) with `agent_id`, `business_id` or `role`, `disagrees_with` (a list of facts that say something else), `changed_at null`, `changed_by null`, `deleted_at null`, `undo_until null` (seven days later) |
| `memory_history` | runtime | `memory_id`, `text`, `changed_at`, `changed_by null`. Append-only. |

A trigger on `tasks` and a test both refuse `state = 'done'` with no row in `task_proof` (R-15). It
is a trigger because a check constraint cannot look at another table. It also refuses `done`
while a step is open or without the yes of the checker, who alone can also send running work back, and any change of state beside those of the journey "One task" and waiting for
the owner. A task that failed or was sent back starts a new
round, which needs new proof. Proof names its round, is only added, while
the task runs, and is never changed or deleted. Steps change only while the task runs. A number carries what it counts, its source and when it was read (R-16, R-17).

The words of a memory change only together with a row in `memory_history` that has the old ones, which a
trigger checks. Its source never changes. An agent is given neither of two memories where one names the other
in `disagrees_with`, as long as both are there. That is a list, so a trigger and not a foreign key checks that
each of them is there. The program refuses to bring one back after `undo_until`; the database does not know its
clock. Nothing from the private side is stored (R-14): whoever
remembers something says on which side it was said.

A call is written before the model is asked, with the most that it can cost, and corrected once when it is
over. So a call whose end nobody saw still counts against the limit. Its cost is in millionths of a cent,
because most calls cost less than a cent and rounding each one would be wrong by many times. It is a whole
number and exact, never a float. `tasks.ai_cost_cents` is the sum of its calls, rounded up. A check refuses a
model outside the EU that is allowed for personal data, and a call with personal data outside the EU (R-20).

`agent_tools` (runtime: `agent_id`, `tool`) says what an agent may read (F26).

`goals` (runtime: `business_id`, `team_id null` for the whole business, `text`, `target`, `reached`, `reached_source` and
`reached_at` all null until something measured it, `set_at`, `set_by null` for the owner, `replaced_at null`) has one that
counts for each place. `results` (runtime: `business_id`, `team_id`, `went_well`, `text`, `learned null`, `task_id null`,
`round null`, `at`) keeps what went well and wrong. A win always names its task and the try that it came from. `tasks.owner_sent_back` keeps when the owner sent work
back, because the other columns forget it. `focuses` (runtime: `business_id`,
`text`, `set_at`, `undone_at null`): what the owner wants the business to put first. The last one that was not taken back counts, and goes
with every step for the business (F82).

## Phase 3: access

| Table | Owner | Columns beyond the conventions |
| --- | --- | --- |
| `secrets` | connect | Made (`0022_vault.sql`). `ciphertext bytea`, `data_key_wrapped bytea`, `key_version`, `kind` (check, provider_key). A row cannot be changed, only wrapped again. No other table stores a secret. |
| `connections` | connect | `service`, `group`, `state` (connected, expired, off, trial), `secret_id null`, `limit_cents null`, `used_cents`, `last_used_at`, `hosted_in_eu`, `trial_ends_at null`, `may text[]`, `may_not text[]` |
| `providers` | connect | Made in phase 2. The link to its key came with step 2.8 (`0024_provider_key.sql`). Phase 3 still adds `kind` (key, plan), `state` |
| `service_requests` | connect | `service`, `asked_by` (agent, owner), `agent_id null`, `business_id`, `why`, `cost_text`, `checks jsonb`, `advice` (fits, against), `state`, `question_id` |
| `webhook_events` | connect | `connection_id`, `external_id unique`, `received_at`, `handled_at`, `payload jsonb` |

## Later phases, by their main entities

| Phase | Entities |
| --- | --- |
| 4 Growth core | plan (six answers), evidence, channels, contacts, drafts and messages, content items, tests, results, do-not-contact |
| 5 Idea to business | pains, ideas with scores and counterargument, validation talks and deposits, build runs, store checklist items, lab suggestions and tests |
| 6 Money | ledger entries, budgets and requests, transfers, trading books, trades with exits, journal |
| 7 Growth breadth | social posts per network, ad campaigns, sequences, videos, signals, community threads, reviews, articles, search queries, AI answer checks, fit surveys and talks, trial path and messages, listings |
| 8 Talk and calls | talks, calls, decisions from a call, calendar entries |
| 9 Private side | in the `private` schema: news briefs, mail summaries and drafts, content ideas and forms, videos, channels, results, private settings |

## Example data

The frames all use the same invented numbers, from the brief: seven named businesses, 46
agents, €19,050 in and €8,120 out this month, four questions in the inbox, on Friday
25 December at 10:15. Phase 0 turns that into one seed file so that a screen test and its
frame show the same thing. Example data never ships to production.

`growthos example seed/example.json` puts it into an empty database, and `just dev` does that by itself
for its own database, never for one that was set outside.
The program holds none of it: it reads the file, and only where `GROWTHOS_EXAMPLE_DATA` is `yes`. A
database that has any business, team or industry stays as it is.
Its questions go through the gate like any other, and no service does what they are about.
