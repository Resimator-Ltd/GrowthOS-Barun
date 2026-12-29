-- Which model did which work before, so that a task goes on with the one that it began with, and so that the
-- owner can take a choice back.
--
-- A choice is never changed. Another one takes its place.

alter table app.agent_models
  add column chosen_at timestamptz,
  add column replaced_at timestamptz,
  -- The choice that this one took the place of, when the owner made it. Undo brings that one back.
  add column instead_of uuid,
  add constraint replaced_after_chosen check (replaced_at >= chosen_at),
  add foreign key (workspace_id, instead_of) references app.agent_models (workspace_id, id);
alter table app.agent_models no force row level security;
update app.agent_models set chosen_at = created_at;
alter table app.agent_models force row level security;
alter table app.agent_models alter column chosen_at set not null;
alter table app.agent_models drop constraint agent_models_workspace_id_agent_id_task_kind_key;
create unique index one_choice_counts on app.agent_models (workspace_id, agent_id, task_kind)
  where replaced_at is null;
create index on app.agent_models (workspace_id, agent_id, task_kind, chosen_at);
create index on app.agent_models (workspace_id, instead_of);

create function app.a_choice_stays() returns trigger
  language plpgsql
as $$
begin
  if old.replaced_at is not null or new.replaced_at is null
     or (new.agent_id, new.task_kind, new.model_id, new.backup_model_id, new.personal_data, new.chosen_at,
         new.instead_of)
        is distinct from
        (old.agent_id, old.task_kind, old.model_id, old.backup_model_id, old.personal_data, old.chosen_at,
         old.instead_of) then
    raise exception using errcode = 'check_violation', constraint = 'a_choice_stays',
      message = 'a choice of a model does not change, another one takes its place';
  end if;
  return new;
end
$$;
create trigger a_choice_stays before update on app.agent_models
  for each row execute function app.a_choice_stays();

-- For the last answer of a model, and what came after it.
create index on app.model_calls (workspace_id, model_id, state, at);
drop index app.model_calls_workspace_id_model_id_idx;

-- When this try began. Empty for the first one, which began with the task.
alter table app.tasks add column tried_at timestamptz;
grant update (tried_at) on app.tasks to growthos_app;
