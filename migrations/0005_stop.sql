-- The emergency stop (R-09). The one with the highest number counts. It is for every team, also one
-- that is made while it lasts. Each team that the owner starts again is added to it, and when that is
-- every team it is over.
create table app.stops (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  stopped_at timestamptz not null,
  stopped_by uuid not null,
  -- Counted by the database, because the clock of a machine can go back.
  number bigint generated always as identity,
  started_teams uuid[] not null default '{}',
  -- When everything that was just being started had started or was refused.
  settled_at timestamptz,
  over boolean not null default false,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (workspace_id, id),
  unique (workspace_id, number),
  foreign key (workspace_id, stopped_by) references app.members (workspace_id, id)
);
create index on app.stops (workspace_id, stopped_by);

alter table app.stops enable row level security;
alter table app.stops force row level security;
create policy own_workspace on app.stops
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());
create trigger touch before update on app.stops for each row execute function app.touch();
revoke update, delete on app.stops from growthos_app;
grant update (started_teams, settled_at, over) on app.stops to growthos_app;

-- An approved action that a stop refused. It is asked again when its team starts (F15).
alter table app.actions
  add column refused_by_stop uuid,
  add check (refused_by_stop is null or state = 'refused'),
  add foreign key (workspace_id, refused_by_stop) references app.stops (workspace_id, id);
create index on app.actions (workspace_id, refused_by_stop) where refused_by_stop is not null;
create index on app.actions (workspace_id, team_id) where state in ('approved', 'running');
grant update (refused_by_stop) on app.actions to growthos_app;
