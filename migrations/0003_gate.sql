-- The owner gate: what was proposed, what the owner was asked, what was approved, and the log.
--
-- The app may add rows, and may change only the columns named below. What the owner was shown can
-- not be changed by it at all. The log can be changed by nobody.

-- Words for the owner have a letter or a digit. There are too many kinds of blanks to name them.
create function app.says_something(words text) returns boolean
  language sql immutable
  return words ~ '[[:alnum:]]';

create table app.actions (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  agent_id uuid not null,
  team_id uuid not null,
  role text not null check (role <> ''),
  business_id uuid,
  class text not null check (class in ('money', 'publish', 'message', 'live_trade',
    'sign_up_or_pay', 'accept_terms', 'secret_change', 'destructive', 'other')),
  kind text not null check (kind <> ''),
  -- `json` and not `jsonb`, because it keeps the text exactly as it was hashed.
  payload json not null,
  -- The budget that is raised, or in which money is moved.
  budget_id uuid,
  moved_cents bigint,
  -- Zero when it is free.
  cost_cents bigint not null check (cost_cents >= 0),
  currency char(3) not null check (currency ~ '^[A-Z]{3}$'),
  reversible boolean not null,
  idempotency_key text not null check (idempotency_key <> ''),
  -- `proposed` is what happens when a question gets no answer. It is decided again at that time.
  state text not null check (state in
    ('proposed', 'waiting', 'approved', 'running', 'done', 'failed', 'refused', 'undone')),
  run_after timestamptz,
  ran_at timestamptz,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (workspace_id, id),
  unique (workspace_id, idempotency_key),
  check (moved_cents is null or budget_id is not null),
  check (budget_id is null or class = 'money'),
  check (state not in ('approved', 'running') or run_after is not null),
  check (state <> 'running' or ran_at is not null),
  foreign key (workspace_id, agent_id) references app.agents (workspace_id, id),
  foreign key (workspace_id, team_id) references app.teams (workspace_id, id),
  foreign key (workspace_id, business_id) references app.businesses (workspace_id, id)
);
create index on app.actions (workspace_id, agent_id);
create index on app.actions (workspace_id, team_id);
create index on app.actions (workspace_id, business_id);
create index on app.actions (workspace_id, budget_id) where budget_id is not null;

create table app.questions (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  action_id uuid not null,
  question text not null check (app.says_something(question)),
  recommendation text not null check (app.says_something(recommendation)),
  why text not null check (app.says_something(why)),
  cost_text text not null check (app.says_something(cost_text)),
  yes_label text not null check (app.says_something(yes_label)),
  no_label text not null check (app.says_something(no_label)),
  if_no_answer text not null check (app.says_something(if_no_answer)),
  -- What then runs. Empty when nothing does.
  no_answer_action_id uuid check (no_answer_action_id <> action_id),
  -- Both are given, so that a question without a deadline says so and none is forgotten.
  no_deadline boolean not null,
  expires_at timestamptz,
  -- When the action starts after a yes. Empty when at once.
  starts_at timestamptz,
  filter text check (filter in ('money', 'start', 'access')),
  plan json not null,
  -- "Always do this", when it is offered.
  always_text text check (app.says_something(always_text)),
  always_scope text check (always_scope in ('agent', 'business', 'role')),
  always_budget_id uuid,
  always_up_to_cents bigint check (always_up_to_cents > 0),
  shown_hash bytea not null check (octet_length(shown_hash) = 32),
  asked_at timestamptz not null,
  state text not null default 'open' check (state in ('open', 'answered', 'expired', 'undone')),
  answer text check (answer in ('yes', 'no')),
  answered_at timestamptz,
  answered_by uuid,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (workspace_id, id),
  unique (workspace_id, action_id),
  check (no_deadline = (expires_at is null)),
  check (expires_at > asked_at),
  -- Without a deadline there is no moment for it.
  constraint silence_has_a_deadline check (no_answer_action_id is null or not no_deadline),
  check ((always_text is null) = (always_scope is null)),
  check ((always_budget_id is null) = (always_up_to_cents is null)),
  check (always_budget_id is null or always_text is not null),
  check ((answer is null) = (answered_at is null)),
  check ((answer is null) = (answered_by is null)),
  check (state <> 'answered' or answer is not null),
  foreign key (workspace_id, action_id) references app.actions (workspace_id, id),
  foreign key (workspace_id, no_answer_action_id) references app.actions (workspace_id, id),
  foreign key (workspace_id, answered_by) references app.members (workspace_id, id)
);
create index on app.questions (workspace_id, no_answer_action_id);
create index on app.questions (workspace_id, answered_by);
create index on app.questions (workspace_id, expires_at) where state = 'open';

create table app.question_proof (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  question_id uuid not null,
  label text not null check (app.says_something(label)),
  url text not null check (url <> ''),
  fetched_at timestamptz not null,
  created_at timestamptz not null default now(),
  unique (workspace_id, id),
  foreign key (workspace_id, question_id) references app.questions (workspace_id, id)
);
create index on app.question_proof (workspace_id, question_id);

create table app.standing_rules (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  scope text not null check (scope in ('agent', 'business', 'role')),
  agent_id uuid,
  business_id uuid,
  role text check (role <> ''),
  -- Either a kind of ordinary action, or moves inside one budget up to an amount a month.
  kind text check (kind <> ''),
  budget_id uuid,
  up_to_cents bigint check (up_to_cents > 0),
  currency char(3) check (currency ~ '^[A-Z]{3}$'),
  text text not null check (app.says_something(text)),
  made_from_question_id uuid not null,
  made_at timestamptz not null,
  revoked_at timestamptz,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (workspace_id, id),
  check ((scope = 'agent') = (agent_id is not null)),
  check ((scope = 'business') = (business_id is not null)),
  check ((scope = 'role') = (role is not null)),
  check ((kind is null) = (budget_id is not null)),
  check ((budget_id is null) = (up_to_cents is null)),
  check ((budget_id is null) = (currency is null)),
  foreign key (workspace_id, agent_id) references app.agents (workspace_id, id),
  foreign key (workspace_id, business_id) references app.businesses (workspace_id, id),
  foreign key (workspace_id, made_from_question_id) references app.questions (workspace_id, id)
);
create index on app.standing_rules (workspace_id, agent_id);
create index on app.standing_rules (workspace_id, business_id);
create index on app.standing_rules (workspace_id, made_from_question_id);

create table app.approvals (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  action_id uuid not null,
  -- The owner's own yes, an "Always do this", or the permission level of the agent.
  given_by text not null check (given_by in ('owner', 'rule', 'permission')),
  member_id uuid,
  standing_rule_id uuid,
  payload_hash bytea not null check (octet_length(payload_hash) = 32),
  approved_at timestamptz not null,
  valid_until timestamptz not null check (valid_until > approved_at),
  -- When the owner undid the answer. The question is open again and may get another yes.
  taken_back_at timestamptz,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (workspace_id, id),
  check ((given_by = 'owner') = (member_id is not null)),
  check ((given_by = 'rule') = (standing_rule_id is not null)),
  foreign key (workspace_id, action_id) references app.actions (workspace_id, id),
  foreign key (workspace_id, member_id) references app.members (workspace_id, id),
  foreign key (workspace_id, standing_rule_id) references app.standing_rules (workspace_id, id)
);
-- Only one of them counts.
create unique index approvals_one_counts on app.approvals (workspace_id, action_id)
  where taken_back_at is null;
create index on app.approvals (workspace_id, action_id);
create index on app.approvals (workspace_id, member_id);
create index on app.approvals (workspace_id, standing_rule_id);

create table app.audit_log (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  at timestamptz not null,
  actor text not null check (actor in ('owner', 'agent', 'system')),
  -- The member or the agent. Empty for the system.
  actor_id uuid,
  event text not null check (event <> ''),
  action_id uuid,
  detail json not null,
  created_at timestamptz not null default now(),
  check ((actor = 'system') = (actor_id is null)),
  foreign key (workspace_id, action_id) references app.actions (workspace_id, id)
);
create index on app.audit_log (workspace_id, action_id);
create index on app.audit_log (workspace_id, at);

create function app.refuse_change() returns trigger
  language plpgsql
as $$
begin
  raise exception 'the audit log only grows';
end
$$;
create trigger only_grows before update or delete or truncate on app.audit_log
  for each statement execute function app.refuse_change();

revoke update, delete on app.actions, app.questions, app.question_proof, app.standing_rules,
  app.approvals, app.audit_log from growthos_app;
grant update (state, run_after, ran_at) on app.actions to growthos_app;
grant update (state, answer, answered_at, answered_by) on app.questions to growthos_app;
grant update (revoked_at) on app.standing_rules to growthos_app;
grant update (taken_back_at) on app.approvals to growthos_app;

alter table app.actions enable row level security;
alter table app.actions force row level security;
create policy own_workspace on app.actions
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());
create trigger touch before update on app.actions for each row execute function app.touch();

alter table app.questions enable row level security;
alter table app.questions force row level security;
create policy own_workspace on app.questions
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());
create trigger touch before update on app.questions for each row execute function app.touch();

alter table app.question_proof enable row level security;
alter table app.question_proof force row level security;
create policy own_workspace on app.question_proof
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());

alter table app.standing_rules enable row level security;
alter table app.standing_rules force row level security;
create policy own_workspace on app.standing_rules
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());
create trigger touch before update on app.standing_rules for each row execute function app.touch();

alter table app.approvals enable row level security;
alter table app.approvals force row level security;
create policy own_workspace on app.approvals
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());
create trigger touch before update on app.approvals for each row execute function app.touch();

alter table app.audit_log enable row level security;
alter table app.audit_log force row level security;
create policy own_workspace on app.audit_log
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());
