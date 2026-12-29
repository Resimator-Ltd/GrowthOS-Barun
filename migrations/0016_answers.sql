-- What the owner asked an agent, and what came of it (R-16).
--
-- The guard and the keys are those of 0001_identity.sql.

create table app.answers (
  id uuid primary key,
  workspace_id uuid not null default app.current_workspace() references app.workspaces,
  question text not null check (app.says_something(question)),
  -- Empty for "Whoever knows best".
  asked_agent_id uuid,
  -- The one before it in the same talk.
  after_id uuid check (after_id <> id),
  asked_at timestamptz not null,
  -- Who answers. Empty until that is known.
  agent_id uuid,
  state text not null default 'looking' check (state in ('looking', 'answered', 'unknown', 'failed')),
  -- What was done to find it: { agent, text, at }.
  steps jsonb not null default '[]' check (jsonb_typeof(steps) = 'array'),
  -- The answer, or that nobody knows, or why there is none.
  text text check (app.says_something(text)),
  -- How to find out, when nobody knows.
  way text check (app.says_something(way)),
  -- Where it comes from: { label, url, at }.
  sources jsonb not null default '[]' check (jsonb_typeof(sources) = 'array'),
  has_personal_data boolean not null default false,
  over_at timestamptz,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  constraint over_has_words_and_a_time check (
    (state = 'looking') = (text is null) and (state = 'looking') = (over_at is null)
  ),
  constraint somebody_answers check (state not in ('answered', 'unknown') or agent_id is not null),
  -- R-16.
  constraint who_does_not_know_says_how_to_find_out check ((state = 'unknown') = (way is not null)),
  constraint a_number_names_its_source check (
    state <> 'answered' or text !~ '[0-9]' or jsonb_array_length(sources) > 0
  ),
  unique (workspace_id, id),
  foreign key (workspace_id, asked_agent_id) references app.agents (workspace_id, id),
  foreign key (workspace_id, agent_id) references app.agents (workspace_id, id),
  foreign key (workspace_id, after_id) references app.answers (workspace_id, id)
);
create index on app.answers (workspace_id, asked_at);
create index on app.answers (workspace_id, asked_agent_id);
create index on app.answers (workspace_id, agent_id);
create index on app.answers (workspace_id, after_id);
alter table app.answers enable row level security;
alter table app.answers force row level security;
create policy own_workspace on app.answers
  using (workspace_id = app.current_workspace()) with check (workspace_id = app.current_workspace());
create trigger touch before update on app.answers for each row execute function app.touch();

-- What the owner read stays as it was, and what has seen personal data has seen it.
create function app.an_answer_stays() returns trigger
  language plpgsql
as $$
begin
  raise exception using errcode = 'check_violation', constraint = 'an_answer_stays',
    message = 'an answer that was given does not change';
end
$$;
create trigger an_answer_stays before update on app.answers
  for each row when (old.state <> 'looking' or (old.has_personal_data and not new.has_personal_data))
  execute function app.an_answer_stays();
revoke update, delete on app.answers from growthos_app;
grant update (agent_id, state, steps, text, way, sources, has_personal_data, over_at) on app.answers
  to growthos_app;

-- A model thinks about a task or about a question of the owner.
alter table app.model_calls alter column task_id drop not null;
alter table app.model_calls add column answer_id uuid;
alter table app.model_calls
  add constraint about_one_thing check ((task_id is null) <> (answer_id is null)),
  add foreign key (workspace_id, answer_id) references app.answers (workspace_id, id);
create index on app.model_calls (workspace_id, answer_id);
