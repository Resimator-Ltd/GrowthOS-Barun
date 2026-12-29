-- The model router: which models there are, which one does which work of an agent, every call with what it
-- cost, and the stop at an agent's monthly limit.
--
-- The guard and the keys are those of 0001_identity.sql.

-- Who runs models. Owned by `connect`. Its key comes in phase 3, and never into this table.
create table app.providers (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  name text not null check (app.says_something(name)),
  -- Where the provider runs what it is sent. Nothing it offers counts as in the EU without this.
  hosted_in_eu boolean not null,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (workspace_id, id),
  unique (workspace_id, name)
);

-- A model that a provider offers. Owned by `connect`.
create table app.models (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  provider_id uuid not null,
  -- As the provider calls it.
  name text not null check (app.says_something(name)),
  kind text not null check (kind in ('language', 'decision')),
  hosted_in_eu boolean not null,
  allowed_for_personal_data boolean not null,
  -- What a million tokens cost, in whole cents. The most is far above any price there is, so that the
  -- cost of a call always fits.
  input_cents bigint not null check (input_cents between 0 and 1000000),
  output_cents bigint not null check (output_cents between 0 and 1000000),
  currency char(3) not null check (currency ~ '^[A-Z]{3}$'),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  -- R-20.
  constraint personal_data_stays_in_the_eu check (hosted_in_eu or not allowed_for_personal_data),
  unique (workspace_id, id),
  unique (workspace_id, provider_id, name),
  foreign key (workspace_id, provider_id) references app.providers (workspace_id, id)
);

-- What kind of work a task is, such as "ad copy". The agent has a model for each kind. No program starts
-- tasks yet, so no real one has to be named here.
alter table app.tasks add column kind text not null default 'work' check (app.says_something(kind));
alter table app.tasks alter column kind drop default;

-- Which model does which kind of work. Owned by `runtime`, like what follows.
create table app.agent_models (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  agent_id uuid not null,
  task_kind text not null check (app.says_something(task_kind)),
  model_id uuid not null,
  backup_model_id uuid not null check (backup_model_id <> model_id),
  -- Whether this work holds personal data (R-20).
  personal_data boolean not null,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (workspace_id, id),
  unique (workspace_id, agent_id, task_kind),
  foreign key (workspace_id, agent_id) references app.agents (workspace_id, id),
  foreign key (workspace_id, model_id) references app.models (workspace_id, id),
  foreign key (workspace_id, backup_model_id) references app.models (workspace_id, id)
);
create index on app.agent_models (workspace_id, model_id);
create index on app.agent_models (workspace_id, backup_model_id);

-- Every call of a model. It is written before the call with the most that it can cost, so that a call
-- whose end nobody saw still counts.
create table app.model_calls (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  -- Who thinks: the agent of the task, or its checker.
  agent_id uuid not null,
  task_id uuid not null,
  model_id uuid not null,
  -- The model that should have done it, when this is its backup.
  instead_of_model_id uuid check (instead_of_model_id <> model_id),
  personal_data boolean not null,
  region text not null check (region in ('eu', 'outside_eu')),
  at timestamptz not null,
  -- `asked` until it is over. `silent`: no answer, and it is certain that it cost nothing. `unsure`: no
  -- answer in time, so it counts with the most that it can cost.
  state text not null default 'asked' check (state in ('asked', 'answered', 'silent', 'unsure')),
  input_tokens bigint check (input_tokens >= 0),
  output_tokens bigint check (output_tokens >= 0),
  -- In millionths of a cent, because most calls cost less than one cent. It is exact: a price is in whole
  -- cents for a million tokens.
  cost_millionths bigint not null check (cost_millionths >= 0),
  currency char(3) not null check (currency ~ '^[A-Z]{3}$'),
  ms bigint check (ms >= 0),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  constraint personal_data_stays_in_the_eu check (region = 'eu' or not personal_data),
  constraint an_answer_is_counted check (
    (state = 'answered') = (input_tokens is not null)
    and (state = 'answered') = (output_tokens is not null)
  ),
  constraint over_has_a_time check ((state = 'asked') = (ms is null)),
  constraint silence_is_free check (state <> 'silent' or cost_millionths = 0),
  unique (workspace_id, id),
  foreign key (workspace_id, agent_id) references app.agents (workspace_id, id),
  foreign key (workspace_id, task_id) references app.tasks (workspace_id, id),
  foreign key (workspace_id, model_id) references app.models (workspace_id, id),
  foreign key (workspace_id, instead_of_model_id) references app.models (workspace_id, id)
);
-- For what an agent used in a month.
create index on app.model_calls (workspace_id, agent_id, at);
create index on app.model_calls (workspace_id, task_id);
create index on app.model_calls (workspace_id, model_id);
create index on app.model_calls (workspace_id, instead_of_model_id);

create function app.a_call_ends_once() returns trigger
  language plpgsql
as $$
begin
  if old.state <> 'asked' or new.state = 'asked' then
    raise exception using errcode = 'check_violation', constraint = 'a_call_ends_once',
      message = 'a call that is over does not change';
  end if;
  return new;
end
$$;
create trigger a_call_ends_once before update on app.model_calls
  for each row execute function app.a_call_ends_once();
revoke update, delete on app.model_calls from growthos_app;
grant update (state, input_tokens, output_tokens, cost_millionths, ms) on app.model_calls
  to growthos_app;

-- Work can also fail for a reason that says nothing about it, such as a model that does not answer. Then
-- what was wrong with the work itself is kept for the next try, which goes on where this one was.
alter table app.tasks
  add column gave_up boolean not null default false,
  add column remark_before text check (app.says_something(remark_before)),
  add constraint only_failed_work_gave_up check (not gave_up or state = 'failed'),
  add constraint kept_for_the_next_try check (gave_up or remark_before is null);
grant update (gave_up, remark_before) on app.tasks to growthos_app;

-- When an agent reached its monthly limit, which limit that was, and what it asked the owner (R-26). It
-- stands still until the month is over or the limit is higher than that.
alter table app.agents
  add column limit_reached_at timestamptz,
  add column limit_reached_cents bigint,
  add column limit_action_id uuid,
  add constraint limit_reached_is_whole check (
    (limit_reached_at is null) = (limit_reached_cents is null)
    and (limit_reached_at is null) = (limit_action_id is null)
  ),
  add foreign key (workspace_id, limit_action_id) references app.actions (workspace_id, id);
create index on app.agents (workspace_id, limit_action_id);

alter table app.providers enable row level security;
alter table app.providers force row level security;
create policy own_workspace on app.providers
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());
create trigger touch before update on app.providers for each row execute function app.touch();

alter table app.models enable row level security;
alter table app.models force row level security;
create policy own_workspace on app.models
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());
create trigger touch before update on app.models for each row execute function app.touch();

alter table app.agent_models enable row level security;
alter table app.agent_models force row level security;
create policy own_workspace on app.agent_models
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());
create trigger touch before update on app.agent_models for each row execute function app.touch();

alter table app.model_calls enable row level security;
alter table app.model_calls force row level security;
create policy own_workspace on app.model_calls
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());
create trigger touch before update on app.model_calls for each row execute function app.touch();
