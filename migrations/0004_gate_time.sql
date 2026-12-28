-- What happens later: the job queue, undoing an answer, deadlines, and asking again.

-- One row for each thing that must happen at a time (D2). It is saved together with the change that
-- asks for it, so neither exists without the other.
create table app.jobs (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  kind text not null check (kind <> ''),
  -- What it is about: an action or a question.
  subject_id uuid not null,
  -- The same key asks for the same thing, once.
  key text not null check (key <> ''),
  run_at timestamptz not null,
  -- Until then one worker has it. Later another may take it, because the first one is gone.
  leased_until timestamptz,
  attempts integer not null default 0,
  done_at timestamptz,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (workspace_id, key)
);
create index on app.jobs (workspace_id, run_at) where done_at is null;

alter table app.jobs enable row level security;
alter table app.jobs force row level security;
create policy own_workspace on app.jobs
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());
create trigger touch before update on app.jobs for each row execute function app.touch();
revoke update, delete on app.jobs from growthos_app;
grant update (run_at, leased_until, attempts, done_at) on app.jobs to growthos_app;

-- `lost`: it was started, and nobody heard whether it was done. It never starts again by itself.
alter table app.actions drop constraint actions_state_check;
alter table app.actions add constraint actions_state_check check (state in
  ('proposed', 'waiting', 'approved', 'running', 'done', 'failed', 'lost', 'refused'));
alter table app.actions
  add column finished_at timestamptz,
  -- An action that takes another one back. The owner's undo is its approval, and one yes is taken
  -- back once.
  add column reverses_action_id uuid check (reverses_action_id <> id),
  add column reverses_approval_id uuid,
  add check ((reverses_action_id is null) = (reverses_approval_id is null)),
  add check (state not in ('done', 'failed', 'lost') or ran_at is not null),
  add unique (workspace_id, reverses_approval_id),
  add foreign key (workspace_id, reverses_action_id) references app.actions (workspace_id, id),
  add foreign key (workspace_id, reverses_approval_id) references app.approvals (workspace_id, id);
create index on app.actions (workspace_id, reverses_action_id) where reverses_action_id is not null;
grant update (finished_at) on app.actions to growthos_app;

-- An action can be asked about again. Only the last question about it counts.
alter table app.questions drop constraint questions_workspace_id_action_id_key;
alter table app.questions drop constraint questions_state_check;
alter table app.questions add constraint questions_state_check
  check (state in ('open', 'answered', 'expired'));
alter table app.questions
  add column replaced_at timestamptz,
  -- The last time that the owner took an answer back.
  add column undone_at timestamptz,
  add column undone_by uuid,
  add check ((undone_at is null) = (undone_by is null)),
  add foreign key (workspace_id, undone_by) references app.members (workspace_id, id);
create unique index questions_one_counts on app.questions (workspace_id, action_id)
  where replaced_at is null;
create index on app.questions (workspace_id, action_id);
create index on app.questions (workspace_id, undone_by);
grant update (replaced_at, undone_at, undone_by) on app.questions to growthos_app;

-- A yes that was taken back never counts again, and a rule that ended stays ended.
create function app.stays_ended() returns trigger
  language plpgsql
as $$
begin
  raise exception 'what was taken back stays taken back';
end
$$;
create trigger stays_ended before update on app.approvals for each row
  when (old.taken_back_at is distinct from new.taken_back_at and old.taken_back_at is not null)
  execute function app.stays_ended();
create trigger stays_ended before update on app.standing_rules for each row
  when (old.revoked_at is distinct from new.revoked_at and old.revoked_at is not null)
  execute function app.stays_ended();
