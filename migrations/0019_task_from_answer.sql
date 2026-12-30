-- The owner turns an answer into a task. An agent writes the task, in the same talk.

alter table app.answers
  -- What the agent makes is a task, and `text` is its title.
  add column makes_task boolean not null default false,
  -- What the task does that needs the owner's yes (R-01). Empty when nothing does, and then it starts at once.
  add column needs text[] not null default '{}'
    check (needs <@ array['money', 'live_trade', 'message', 'publish'] and array_position(needs, null) is null),
  -- What was proposed to the owner.
  add column action_id uuid,
  add constraint a_task_comes_from_an_answer check (not makes_task or (after_id is not null and question_id is null)),
  add constraint what_needs_a_yes_is_asked check ((cardinality(needs) > 0) = (action_id is not null)),
  add constraint only_a_task_is_asked_about check (action_id is null or (makes_task and state = 'answered')),
  -- The numbers of a task are those of the answer that it comes from.
  drop constraint a_number_names_its_source,
  add constraint a_number_names_its_source check (
    state <> 'answered' or makes_task or text !~ '[0-9]' or jsonb_array_length(sources) > 0
  ),
  add foreign key (workspace_id, action_id) references app.actions (workspace_id, id);
create index on app.answers (workspace_id, action_id);
grant update (needs, action_id) on app.answers to growthos_app;

-- Each written task starts once.
alter table app.tasks
  add column answer_id uuid,
  add unique (workspace_id, answer_id),
  add foreign key (workspace_id, answer_id) references app.answers (workspace_id, id);
