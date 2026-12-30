-- The key of a provider, in the vault (D4, F72). A provider without one is never asked. Owned by `connect`.
alter table app.providers
  add column secret_id uuid,
  add foreign key (workspace_id, secret_id) references app.secrets (workspace_id, id),
  -- A key belongs to one provider.
  add unique (workspace_id, secret_id);
