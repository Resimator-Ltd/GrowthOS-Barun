-- What agents do, step by step, and the proof that it was done (R-15).
--
-- The guard and the keys are those of 0001_identity.sql.

create table app.tasks (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  agent_id uuid not null,
  -- Empty for work that is for no single business.
  business_id uuid,
  title text not null check (app.says_something(title)),
  why text not null check (app.says_something(why)),
  state text not null default 'running'
    check (state in ('running', 'waiting', 'done', 'failed', 'sent_back')),
  -- Counted up each time the work starts again. Proof counts only for the round it was given in.
  round integer not null default 1 check (round > 0),
  -- Nobody checks their own work.
  checker_id uuid not null check (checker_id <> agent_id),
  -- What was wrong, when it failed or was sent back. It stays until the work is done.
  remark text check (app.says_something(remark)),
  started_at timestamptz not null,
  finished_at timestamptz,
  sent_back_at timestamptz,
  ai_cost_cents bigint not null default 0 check (ai_cost_cents >= 0),
  currency char(3) not null default 'EUR' check (currency ~ '^[A-Z]{3}$'),
  minutes integer not null default 0 check (minutes >= 0),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  constraint over_has_a_time
    check ((state in ('done', 'failed', 'sent_back')) = (finished_at is not null)),
  -- Known while the work goes on, so that the page can still say who sent it back and when.
  constraint sent_back_has_a_time check (case
    when state = 'sent_back' then sent_back_at is not null
    when state in ('done', 'failed') then sent_back_at is null
    else true
  end),
  constraint what_was_wrong_is_said
    check (state not in ('failed', 'sent_back') or remark is not null),
  unique (workspace_id, id),
  foreign key (workspace_id, agent_id) references app.agents (workspace_id, id),
  foreign key (workspace_id, business_id) references app.businesses (workspace_id, id),
  foreign key (workspace_id, checker_id) references app.agents (workspace_id, id)
);
create index on app.tasks (workspace_id, agent_id);
create index on app.tasks (workspace_id, business_id);
create index on app.tasks (workspace_id, checker_id);

create table app.task_steps (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  task_id uuid not null,
  position integer not null check (position > 0),
  text text not null check (app.says_something(text)),
  who text not null check (app.says_something(who)),
  state text not null default 'next' check (state in ('done', 'doing', 'next')),
  -- What the step asked the gate for.
  action_id uuid,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (workspace_id, id),
  unique (workspace_id, task_id, position),
  foreign key (workspace_id, task_id) references app.tasks (workspace_id, id),
  foreign key (workspace_id, action_id) references app.actions (workspace_id, id)
);
create unique index one_step_at_a_time on app.task_steps (workspace_id, task_id)
  where state = 'doing';
create index on app.task_steps (workspace_id, action_id);

create table app.task_proof (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  task_id uuid not null,
  round integer not null,
  kind text not null,
  -- The number itself, such as "40 of 40".
  value text,
  -- What the number counts, or what the link opens.
  label text,
  -- Where the number is from, and when it was read (R-16, R-17).
  source text,
  fetched_at timestamptz,
  url text check (url ~ '^https://[^[:space:]]+$'),
  -- What the picture shows, for whoever cannot see it.
  alt_text text,
  created_at timestamptz not null default now(),
  constraint proof_is_whole check (coalesce(case kind
    when 'number' then value ~ '[0-9]' and app.says_something(label)
      and app.says_something(source) and fetched_at is not null
    when 'link' then app.says_something(label) and url is not null
    when 'picture' then app.says_something(alt_text) and url is not null
  end, false)),
  unique (workspace_id, id),
  foreign key (workspace_id, task_id) references app.tasks (workspace_id, id)
);
create index on app.task_proof (workspace_id, task_id, round);

-- What may follow what, as in the journey "One task", and waiting for the owner's answer. A check cannot look at another table, so this
-- is a trigger. It holds for whoever writes, also past the program.
create function app.follow_the_task() returns trigger
  language plpgsql
as $$
begin
  if tg_op = 'INSERT' then
    if new.state <> 'running' or new.round <> 1 then
      raise exception using errcode = 'check_violation', constraint = 'a_task_begins_running',
        message = 'a task begins running';
    end if;
    return new;
  end if;
  if new.state = old.state then
    if (new.finished_at, new.sent_back_at, new.remark)
        is distinct from (old.finished_at, old.sent_back_at, old.remark) then
      raise exception using errcode = 'check_violation', constraint = 'what_happened_stays',
        message = 'what happened to a task changes only with its state';
    end if;
    return new;
  end if;
  if (old.state, new.state) not in (
    ('running', 'waiting'), ('waiting', 'running'),
    ('running', 'done'), ('running', 'failed'),
    ('done', 'sent_back'),
    -- The owner takes the sending back.
    ('sent_back', 'done'),
    ('failed', 'running'), ('sent_back', 'running')
  ) then
    raise exception using errcode = 'check_violation', constraint = 'a_task_goes_its_way',
      message = format('a task that is %s cannot become %s', old.state, new.state);
  end if;
  if old.state in ('failed', 'sent_back') and new.state = 'running' then
    new.round := old.round + 1;
  end if;
  if new.state = 'done' and not exists (
    select from app.task_proof p
     where p.workspace_id = new.workspace_id and p.task_id = new.id and p.round = new.round
  ) then
    raise exception using errcode = 'check_violation', constraint = 'done_needs_proof',
      message = 'a task without proof cannot be done';
  end if;
  if new.state = 'done' and exists (
    select from app.task_steps s
     where s.workspace_id = new.workspace_id and s.task_id = new.id and s.state <> 'done'
  ) then
    raise exception using errcode = 'check_violation', constraint = 'done_needs_every_step',
      message = 'a task with a step that is not done cannot be done';
  end if;
  return new;
end
$$;
create trigger follow_the_task before insert or update on app.tasks
  for each row execute function app.follow_the_task();

-- Proof is for the work that is being done now. It names its round, so proof that comes late does
-- not count for the next one. It is given while the task runs, and stays.
create function app.prove_the_running_task() returns trigger
  language plpgsql
as $$
begin
  perform from app.tasks t
    where t.workspace_id = new.workspace_id and t.id = new.task_id and t.state = 'running'
      and t.round = new.round
      for share;
  if not found then
    raise exception using errcode = 'check_violation', constraint = 'proof_is_for_running_work',
      message = 'proof is given while the task runs';
  end if;
  return new;
end
$$;
create trigger prove_the_running_task before insert on app.task_proof
  for each row execute function app.prove_the_running_task();

-- A step is only done while the task runs.
create function app.step_in_the_running_task() returns trigger
  language plpgsql
as $$
begin
  perform from app.tasks t
    where t.workspace_id = new.workspace_id and t.id = new.task_id and t.state = 'running'
      for share;
  if not found then
    raise exception using errcode = 'check_violation', constraint = 'steps_are_for_running_work',
      message = 'a step changes only while the task runs';
  end if;
  return new;
end
$$;
create trigger step_in_the_running_task before insert or update on app.task_steps
  for each row execute function app.step_in_the_running_task();

create function app.proof_stays() returns trigger
  language plpgsql
as $$
begin
  raise exception 'proof is never changed or taken away';
end
$$;
create trigger proof_stays before update or delete or truncate on app.task_proof
  for each statement execute function app.proof_stays();

revoke update, delete on app.tasks, app.task_steps, app.task_proof from growthos_app;
grant update (state, remark, finished_at, sent_back_at, ai_cost_cents, minutes) on app.tasks
  to growthos_app;
grant update (state, action_id) on app.task_steps to growthos_app;

alter table app.tasks enable row level security;
alter table app.tasks force row level security;
create policy own_workspace on app.tasks
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());
create trigger touch before update on app.tasks for each row execute function app.touch();

alter table app.task_steps enable row level security;
alter table app.task_steps force row level security;
create policy own_workspace on app.task_steps
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());
create trigger touch before update on app.task_steps for each row execute function app.touch();

alter table app.task_proof enable row level security;
alter table app.task_proof force row level security;
create policy own_workspace on app.task_proof
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());
