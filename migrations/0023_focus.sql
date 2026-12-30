-- What the owner wants a business to put first (F32). The last one that was not taken back counts.
--
-- The guard and the keys are those of 0001_identity.sql.

create table app.focuses (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  business_id uuid not null,
  text text not null check (app.says_something(text)),
  set_at timestamptz not null,
  -- The owner took it back, and the one before counts again.
  undone_at timestamptz,
  created_at timestamptz not null default now(),
  constraint undone_after_set check (undone_at >= set_at),
  unique (workspace_id, id),
  foreign key (workspace_id, business_id) references app.businesses (workspace_id, id)
);
create index on app.focuses (workspace_id, business_id, id);

-- The words stay as they were written.
revoke update, delete on app.focuses from growthos_app;
grant update (undone_at) on app.focuses to growthos_app;

alter table app.focuses enable row level security;
alter table app.focuses force row level security;
create policy own_workspace on app.focuses
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());
