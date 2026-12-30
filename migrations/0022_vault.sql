-- Keys and tokens of the owner (D4, F69 to F71). Owned by `connect`, and no other table holds one. Each value is
-- encrypted with a data key of its own, and that one with the master key, which is in a file outside the
-- database. Both are bound to the row, its workspace, its kind and whose it is, so neither opens elsewhere.
create table app.secrets (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  -- `check` holds nothing secret. It tells at every start whether the master key is the right one.
  kind text not null check (kind in ('check', 'provider_key')),
  -- What was used only once, then the value, then its seal.
  ciphertext bytea not null check (octet_length(ciphertext) > 28),
  data_key_wrapped bytea not null check (octet_length(data_key_wrapped) = 60),
  -- Counts the master keys, so that a row that was left behind can be seen.
  key_version integer not null check (key_version > 0),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (workspace_id, id)
);
create unique index one_check on app.secrets (workspace_id) where kind = 'check';

-- A value never changes. A new one is a new row, and only another master key wraps the data key again.
revoke update on app.secrets from growthos_app;
grant update (data_key_wrapped, key_version) on app.secrets to growthos_app;

alter table app.secrets enable row level security;
alter table app.secrets force row level security;
create policy own_workspace on app.secrets
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());
create trigger touch before update on app.secrets for each row execute function app.touch();
