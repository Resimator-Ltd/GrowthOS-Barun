-- What an agent may read (R-22), and whether a task has seen personal data (R-20).
--
-- The guard and the keys are those of 0001_identity.sql.

create table app.agent_tools (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  agent_id uuid not null,
  -- The name of a tool that the program knows. Any other name gives nothing.
  tool text not null check (app.says_something(tool)),
  created_at timestamptz not null default now(),
  unique (workspace_id, id),
  unique (workspace_id, agent_id, tool),
  foreign key (workspace_id, agent_id) references app.agents (workspace_id, id)
);
alter table app.agent_tools enable row level security;
alter table app.agent_tools force row level security;
create policy own_workspace on app.agent_tools
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());
-- A tool is given or taken away, and never turned into another one.
revoke update on app.agent_tools from growthos_app;

-- Once a task has seen personal data, what it found may hold some, for whoever goes on with it. So this is
-- set and never taken back.
alter table app.tasks add column has_personal_data boolean not null default false;
grant update (has_personal_data) on app.tasks to growthos_app;

create function app.personal_data_stays_personal() returns trigger
  language plpgsql
as $$
begin
  raise exception using errcode = 'check_violation', constraint = 'personal_data_stays_personal',
    message = 'a task that has seen personal data has seen it';
end
$$;
create trigger personal_data_stays_personal before update on app.tasks
  for each row when (old.has_personal_data and not new.has_personal_data)
  execute function app.personal_data_stays_personal();
