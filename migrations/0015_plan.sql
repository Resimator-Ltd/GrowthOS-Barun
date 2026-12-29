-- What a business and its teams want to reach, and what went well and wrong on the way (F32).
--
-- The guard and the keys are those of 0001_identity.sql.

create table app.goals (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  business_id uuid not null,
  -- Empty for the goal of the whole business.
  team_id uuid,
  text text not null check (app.says_something(text)),
  target integer not null check (target > 0),
  -- How far it is, who says so and when that was. Empty until something measured it (R-17).
  reached integer check (reached >= 0),
  reached_source text check (app.says_something(reached_source)),
  reached_at timestamptz,
  set_at timestamptz not null,
  -- The agent that set it. Empty when it was the owner.
  set_by uuid,
  -- Another goal took its place. It stays, so that nobody has to remember what was wanted before.
  replaced_at timestamptz,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  constraint a_figure_has_its_source check (
    (reached is null) = (reached_source is null) and (reached is null) = (reached_at is null)
  ),
  unique (workspace_id, id),
  foreign key (workspace_id, business_id) references app.businesses (workspace_id, id),
  foreign key (workspace_id, team_id) references app.teams (workspace_id, id),
  foreign key (workspace_id, set_by) references app.agents (workspace_id, id)
);
create unique index one_goal_counts on app.goals (workspace_id, business_id, team_id)
  nulls not distinct where replaced_at is null;
create index on app.goals (workspace_id, business_id);
create index on app.goals (workspace_id, team_id);
create index on app.goals (workspace_id, set_by);

create table app.results (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  business_id uuid not null,
  team_id uuid not null,
  went_well boolean not null,
  text text not null check (app.says_something(text)),
  -- What it taught. Only of something that went wrong.
  learned text check (app.says_something(learned)),
  -- The work that it came from, and which try of it. Another try has other proof.
  task_id uuid,
  round integer check (round > 0),
  at timestamptz not null,
  created_at timestamptz not null default now(),
  constraint only_a_miss_teaches check (learned is null or not went_well),
  -- What went well has work with proof behind it (R-15).
  constraint a_win_names_its_task
    check (not went_well or (task_id is not null and round is not null)),
  unique (workspace_id, id),
  foreign key (workspace_id, business_id) references app.businesses (workspace_id, id),
  foreign key (workspace_id, team_id) references app.teams (workspace_id, id),
  foreign key (workspace_id, task_id) references app.tasks (workspace_id, id)
);
create index on app.results (workspace_id, business_id, at);
create index on app.results (workspace_id, team_id);
create index on app.results (workspace_id, task_id);
-- What is said twice, because the first answer was lost, stands there once. An index takes no long text.
create unique index a_win_stands_there_once on app.results (workspace_id, task_id, round, md5(text))
  where went_well;

-- A check cannot look at another table, so this is a trigger. A shared team works for every business.
create function app.team_fits_business() returns trigger
  language plpgsql
as $$
begin
  if exists (select from app.teams t
              where t.workspace_id = new.workspace_id and t.id = new.team_id
                and t.business_id <> new.business_id) then
    raise exception using errcode = 'check_violation', constraint = 'team_fits_business',
      message = 'the team belongs to another business';
  end if;
  return new;
end
$$;
create trigger team_fits_business before insert on app.goals
  for each row execute function app.team_fits_business();
create trigger team_fits_business before insert on app.results
  for each row execute function app.team_fits_business();

revoke update, delete on app.goals, app.results from growthos_app;
grant update (reached, reached_source, reached_at, replaced_at) on app.goals to growthos_app;

alter table app.goals enable row level security;
alter table app.goals force row level security;
create policy own_workspace on app.goals
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());
create trigger touch before update on app.goals for each row execute function app.touch();

alter table app.results enable row level security;
alter table app.results force row level security;
create policy own_workspace on app.results
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());

-- When the owner sent the work back, each time. One that the owner took back again does not count. The
-- other columns forget it when the work is done again.
alter table app.tasks add column owner_sent_back timestamptz[] not null default '{}';
grant update (owner_sent_back) on app.tasks to growthos_app;
-- What is still known of the time before.
alter table app.tasks no force row level security;
update app.tasks set owner_sent_back = array[sent_back_at]
 where sent_back_at is not null and sent_back_by is null;
alter table app.tasks force row level security;
