-- How a task is worked on: what each step found, who is at it now, and the yes of the checker.
--
-- Until here nothing wrote a task, so the new checks meet no old row.

alter table app.tasks
  -- The agent that works on it at this moment, which is also the checker while it checks.
  add column at_work uuid,
  -- The checker, when it accepted this try.
  add column checked_by uuid,
  -- The checker, when it sent the work back. Empty when the owner did.
  add column sent_back_by uuid,
  -- What the owner wrote when sending it back. Kept until it is done, also when a later try fails.
  add column owner_said text check (app.says_something(owner_said)),
  -- How often in a row the checker sent it back.
  add column returned integer not null default 0 check (returned >= 0),
  add constraint only_open_work_is_worked_on
    check (at_work is null or state in ('running', 'sent_back')),
  add constraint done_is_checked
    check (state <> 'done' or coalesce(checked_by = checker_id, false)),
  add constraint only_the_checker_checks check (checked_by = checker_id),
  add constraint only_the_checker_sends_back
    check (sent_back_by is null or (sent_back_by = checker_id and sent_back_at is not null)),
  add foreign key (workspace_id, at_work) references app.agents (workspace_id, id),
  add foreign key (workspace_id, checked_by) references app.agents (workspace_id, id),
  add foreign key (workspace_id, sent_back_by) references app.agents (workspace_id, id);
create index on app.tasks (workspace_id, at_work);
create index on app.tasks (workspace_id, checked_by);
create index on app.tasks (workspace_id, sent_back_by);
grant update (at_work, checked_by, sent_back_by, owner_said, returned) on app.tasks
  to growthos_app;

alter table app.task_steps
  -- What it found or did, for the steps after it.
  add column found text check (app.says_something(found)),
  -- How often it asked the gate for something in this try.
  add column proposals integer not null default 0 check (proposals >= 0),
  -- The last action that was done or may have been, when the step asked for another one since.
  add column earlier_action_id uuid,
  add constraint a_done_step_found_something check (state <> 'done' or found is not null),
  add foreign key (workspace_id, earlier_action_id) references app.actions (workspace_id, id);
create index on app.task_steps (workspace_id, earlier_action_id);
grant update (found, proposals, earlier_action_id) on app.task_steps to growthos_app;

create or replace function app.follow_the_task() returns trigger
  language plpgsql
as $$
begin
  if tg_op = 'INSERT' then
    if new.state <> 'running' or new.round <> 1 then
      raise exception using errcode = 'check_violation', constraint = 'a_task_begins_running',
        message = 'a task begins running';
    end if;
    return new;
  end if;
  if new.state = old.state then
    if (new.finished_at, new.sent_back_at, new.remark, new.checked_by, new.sent_back_by,
        new.owner_said)
        is distinct from (old.finished_at, old.sent_back_at, old.remark, old.checked_by,
        old.sent_back_by, old.owner_said) then
      raise exception using errcode = 'check_violation', constraint = 'what_happened_stays',
        message = 'what happened to a task changes only with its state';
    end if;
    return new;
  end if;
  if (old.state, new.state) not in (
    ('running', 'waiting'), ('waiting', 'running'),
    ('running', 'done'), ('running', 'failed'),
    ('done', 'sent_back'),
    -- By the checker, before it was done.
    ('running', 'sent_back'),
    -- The owner takes the sending back.
    ('sent_back', 'done'),
    ('failed', 'running'), ('sent_back', 'running')
  ) or (new.state = 'sent_back' and (old.state = 'running') <> (new.sent_back_by is not null))
    or (old.state = 'sent_back' and new.state = 'done' and old.sent_back_by is not null) then
    raise exception using errcode = 'check_violation', constraint = 'a_task_goes_its_way',
      message = format('a task that is %s cannot become %s', old.state, new.state);
  end if;
  if old.state in ('failed', 'sent_back') and new.state = 'running' then
    new.round := old.round + 1;
  end if;
  if new.state = 'done' and not exists (
    select from app.task_proof p
     where p.workspace_id = new.workspace_id and p.task_id = new.id and p.round = new.round
  ) then
    raise exception using errcode = 'check_violation', constraint = 'done_needs_proof',
      message = 'a task without proof cannot be done';
  end if;
  if new.state = 'done' and exists (
    select from app.task_steps s
     where s.workspace_id = new.workspace_id and s.task_id = new.id and s.state <> 'done'
  ) then
    raise exception using errcode = 'check_violation', constraint = 'done_needs_every_step',
      message = 'a task with a step that is not done cannot be done';
  end if;
  return new;
end
$$;
