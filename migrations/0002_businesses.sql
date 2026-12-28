-- Industries, businesses, teams and agents. They hold data only: nothing here runs.
--
-- The guard and the keys are those of 0001_identity.sql: every row belongs to a workspace, and so
-- does everything it points at.

create table app.industries (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  name text not null check (name <> ''),
  icon text not null default '',
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (workspace_id, id)
);

create table app.businesses (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  industry_id uuid,
  name text not null check (name <> ''),
  -- Brief, Validating, Designing, Building, Launching, Selling, Growing.
  stage smallint not null check (stage between 1 and 7),
  running text not null check (running in ('none', 'partly', 'fully')),
  -- Empty until something measured it.
  health text check (health in ('good', 'watch', 'act')),
  health_text text,
  summary text,
  paused_at timestamptz,
  dropped_at timestamptz,
  undo_until timestamptz,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (workspace_id, id),
  foreign key (workspace_id, industry_id) references app.industries (workspace_id, id)
);
create index on app.businesses (workspace_id, industry_id);

create table app.teams (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  -- Empty for a shared team and for headquarters.
  business_id uuid,
  name text not null check (name <> ''),
  budget_cents bigint not null check (budget_cents >= 0),
  spent_cents bigint not null default 0 check (spent_cents >= 0),
  currency char(3) not null check (currency ~ '^[A-Z]{3}$'),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (workspace_id, id),
  foreign key (workspace_id, business_id) references app.businesses (workspace_id, id)
);
create index on app.teams (workspace_id, business_id);

create table app.agents (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  team_id uuid not null,
  name text not null check (name <> ''),
  role text not null check (role <> ''),
  face text not null default '',
  permission text not null check (permission in ('suggest', 'ask', 'report', 'act')),
  -- Empty for those who report to the owner.
  reports_to uuid check (reports_to <> id),
  checker_id uuid check (checker_id <> id),
  monthly_limit_cents bigint not null check (monthly_limit_cents >= 0),
  currency char(3) not null check (currency ~ '^[A-Z]{3}$'),
  schedule jsonb,
  judged_on text,
  state text not null
    check (state in ('working', 'talking', 'looking', 'walking', 'waiting', 'stuck', 'paused')),
  since timestamptz not null,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (workspace_id, id),
  foreign key (workspace_id, team_id) references app.teams (workspace_id, id),
  foreign key (workspace_id, reports_to) references app.agents (workspace_id, id),
  foreign key (workspace_id, checker_id) references app.agents (workspace_id, id)
);
create index on app.agents (workspace_id, team_id);
create index on app.agents (workspace_id, reports_to);
create index on app.agents (workspace_id, checker_id);

alter table app.industries enable row level security;
alter table app.industries force row level security;
create policy own_workspace on app.industries
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());
create trigger touch before update on app.industries for each row execute function app.touch();

alter table app.businesses enable row level security;
alter table app.businesses force row level security;
create policy own_workspace on app.businesses
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());
create trigger touch before update on app.businesses for each row execute function app.touch();

alter table app.teams enable row level security;
alter table app.teams force row level security;
create policy own_workspace on app.teams
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());
create trigger touch before update on app.teams for each row execute function app.touch();

alter table app.agents enable row level security;
alter table app.agents force row level security;
create policy own_workspace on app.agents
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());
create trigger touch before update on app.agents for each row execute function app.touch();
