-- What the owner lets a provider cost in a month (R-26). Nothing until the owner sets it. What was spent is
-- counted from the calls and stands nowhere else. Owned by `connect`.
alter table app.providers
  add column limit_cents bigint check (limit_cents >= 0),
  add column limit_currency char(3) check (limit_currency ~ '^[A-Z]{3}$'),
  add constraint a_limit_has_a_currency check ((limit_cents is null) = (limit_currency is null));

-- For what the models of a provider cost in a month, before every call. The one with the state in front of the
-- time would read all the months.
create index on app.model_calls (workspace_id, model_id, at);

-- The question that a task waits for when a provider is at its limit and there is no other one for the work.
-- The agent goes on with work for which it has another model, so this is about the task and not about the agent.
alter table app.tasks
  add column limit_action_id uuid,
  -- Until then it does not try again by itself.
  add column limit_waits_until timestamptz,
  add constraint a_wait_for_a_limit_has_an_end
    check ((limit_action_id is null) = (limit_waits_until is null)),
  add constraint only_work_that_stands_waits_for_a_limit
    check (limit_action_id is null or state in ('waiting', 'sent_back')),
  add foreign key (workspace_id, limit_action_id) references app.actions (workspace_id, id);
create index on app.tasks (workspace_id, limit_action_id);
grant update (limit_action_id, limit_waits_until) on app.tasks to growthos_app;
