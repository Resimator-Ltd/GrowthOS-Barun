-- The workspace guard, and the tables for signing in.
--
-- Every table in `app` has row-level security, so Postgres itself keeps workspaces apart (D13). A
-- query that forgets the workspace sees nothing of another one. `Store::begin` says which
-- workspace a transaction is for.

create extension if not exists citext;

-- All work is done as this role. It owns nothing, so no table lets it past its guard. Roles belong
-- to the whole server, so another database may have made it already. One that could pass the guard
-- is refused.
do $$
begin
  if not exists (select from pg_roles where rolname = 'growthos_app') then
    create role growthos_app nologin;
  end if;
  if exists (select from pg_roles where rolname = 'growthos_app' and (rolsuper or rolbypassrls))
     or exists (select from pg_auth_members where member = 'growthos_app'::regrole) then
    raise exception 'the role growthos_app can pass the workspace guard'
      using hint = 'It must not be a superuser, bypass row-level security or belong to another role.';
  end if;
  if not pg_has_role(current_user, 'growthos_app', 'set') then
    execute format('grant growthos_app to %I with set true', current_user);
  end if;
end
$$;

create schema app;
grant usage on schema app to growthos_app;
alter default privileges in schema app
  grant select, insert, update, delete on tables to growthos_app;

create function app.current_workspace() returns uuid
  language sql stable
  return nullif(current_setting('app.workspace_id', true), '')::uuid;

create function app.touch() returns trigger
  language plpgsql
as $$
begin
  new.updated_at := now();
  return new;
end
$$;

create table app.workspaces (
  id uuid primary key,
  name text not null check (name <> ''),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

create table app.members (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  email citext not null unique check (email <> ''),
  role text not null check (role in ('owner')),
  time_zone text not null default 'Europe/Helsinki',
  look text not null default 'day' check (look in ('day', 'night', 'auto')),
  language text not null default 'en' check (language in ('en')),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  -- For the keys below. A foreign key is checked past row-level security, so it must name the
  -- workspace itself.
  unique (workspace_id, id)
);

-- A link or a session is stored as a SHA-256 hash, never as the secret itself.
create table app.sign_in_links (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace(),
  member_id uuid not null,
  token_hash bytea not null unique check (octet_length(token_hash) = 32),
  expires_at timestamptz not null,
  used_at timestamptz,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  foreign key (workspace_id, member_id) references app.members (workspace_id, id) on delete cascade
);
create index on app.sign_in_links (workspace_id, member_id);

create table app.sessions (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace(),
  member_id uuid not null,
  token_hash bytea not null unique check (octet_length(token_hash) = 32),
  expires_at timestamptz not null,
  last_seen_at timestamptz not null,
  user_agent text,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  foreign key (workspace_id, member_id) references app.members (workspace_id, id) on delete cascade
);
create index on app.sessions (workspace_id, member_id);

alter table app.workspaces enable row level security;
alter table app.workspaces force row level security;
create policy own_workspace on app.workspaces
  using (id = app.current_workspace()) with check (id = app.current_workspace());

alter table app.members enable row level security;
alter table app.members force row level security;
create policy own_workspace on app.members
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());

alter table app.sign_in_links enable row level security;
alter table app.sign_in_links force row level security;
create policy own_workspace on app.sign_in_links
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());

alter table app.sessions enable row level security;
alter table app.sessions force row level security;
create policy own_workspace on app.sessions
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());

create trigger touch before update on app.workspaces for each row execute function app.touch();
create trigger touch before update on app.members for each row execute function app.touch();
create trigger touch before update on app.sign_in_links for each row execute function app.touch();
create trigger touch before update on app.sessions for each row execute function app.touch();
