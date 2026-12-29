-- What agents remember: facts, events, methods, lessons, and what the owner said.
--
-- The guard and the keys are those of 0001_identity.sql.

create table app.memory (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  kind text not null check (kind in ('you', 'fact', 'event', 'method', 'lesson')),
  text text not null check (app.says_something(text)),
  -- Where it comes from, in words, and since when it holds. Every line names its source.
  source_label text not null check (app.says_something(source_label)),
  source_url text check (source_url ~ '^https://[^[:space:]]+$'),
  source_date timestamptz not null,
  -- The agent that wrote it. Empty when it was the owner.
  by_agent_id uuid,
  -- Who may use it.
  scope text not null check (scope in ('agent', 'business', 'role', 'all')),
  agent_id uuid,
  business_id uuid,
  role text check (app.says_something(role)),
  -- Facts that say something else. One of the two names the other, and agents use neither until the owner
  -- settles it.
  disagrees_with uuid[] not null default '{}',
  -- When its words were changed the last time, and by which agent. Empty for the owner.
  changed_at timestamptz,
  changed_by uuid,
  deleted_at timestamptz,
  -- Until then it can come back (R-08).
  undo_until timestamptz,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  constraint scope_is_whole check (
    (scope = 'agent') = (agent_id is not null)
    and (scope = 'business') = (business_id is not null)
    and (scope = 'role') = (role is not null)
  ),
  constraint deleted_for_seven_days
    check (undo_until is not distinct from deleted_at + interval '168 hours'),
  constraint only_a_change_has_a_changer check (changed_by is null or changed_at is not null),
  unique (workspace_id, id),
  foreign key (workspace_id, by_agent_id) references app.agents (workspace_id, id),
  foreign key (workspace_id, agent_id) references app.agents (workspace_id, id),
  foreign key (workspace_id, business_id) references app.businesses (workspace_id, id),
  foreign key (workspace_id, changed_by) references app.agents (workspace_id, id)
);
create index on app.memory (workspace_id, by_agent_id);
create index on app.memory (workspace_id, agent_id);
create index on app.memory (workspace_id, business_id);
create index on app.memory (workspace_id, changed_by);

-- What a memory said before it was corrected.
create table app.memory_history (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  memory_id uuid not null,
  text text not null check (app.says_something(text)),
  -- When these words were replaced, and by which agent. Empty for the owner.
  changed_at timestamptz not null,
  changed_by uuid,
  created_at timestamptz not null default now(),
  unique (workspace_id, id),
  foreign key (workspace_id, memory_id) references app.memory (workspace_id, id),
  foreign key (workspace_id, changed_by) references app.agents (workspace_id, id)
);
create index on app.memory_history (workspace_id, memory_id);
create index on app.memory_history (workspace_id, changed_by);

-- No wording is lost, whoever changes it. A check cannot look at another table, so this is a trigger.
create function app.keep_the_old_wording() returns trigger
  language plpgsql
as $$
begin
  if new.text is distinct from old.text and not exists (
    select from app.memory_history h
     where h.workspace_id = old.workspace_id and h.memory_id = old.id and h.text = old.text
       and h.changed_at = new.changed_at and h.changed_by is not distinct from new.changed_by
  ) then
    raise exception using errcode = 'check_violation', constraint = 'the_old_wording_is_kept',
      message = 'the old wording of a memory is kept';
  end if;
  return new;
end
$$;
create trigger keep_the_old_wording before update on app.memory
  for each row execute function app.keep_the_old_wording();

-- A list has no foreign key, so this looks whether each of them is there. No memory is ever taken away.
create function app.disagree_with_others() returns trigger
  language plpgsql
as $$
begin
  if new.id = any (new.disagrees_with) or exists (
    select from unnest(new.disagrees_with) as named (id)
     where not exists (select from app.memory m
                        where m.workspace_id = new.workspace_id and m.id = named.id)
  ) then
    raise exception using errcode = 'check_violation', constraint = 'it_disagrees_with_others',
      message = 'a memory disagrees only with others that are there';
  end if;
  return new;
end
$$;
create trigger disagree_with_others before insert or update of disagrees_with on app.memory
  for each row execute function app.disagree_with_others();

create function app.memory_history_stays() returns trigger
  language plpgsql
as $$
begin
  raise exception 'the history of a memory is never changed or taken away';
end
$$;
create trigger memory_history_stays before update or delete or truncate on app.memory_history
  for each statement execute function app.memory_history_stays();

revoke update, delete on app.memory, app.memory_history from growthos_app;
grant update (text, changed_at, changed_by, disagrees_with, deleted_at, undo_until) on app.memory
  to growthos_app;

alter table app.memory enable row level security;
alter table app.memory force row level security;
create policy own_workspace on app.memory
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());
create trigger touch before update on app.memory for each row execute function app.touch();

alter table app.memory_history enable row level security;
alter table app.memory_history force row level security;
create policy own_workspace on app.memory_history
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());
