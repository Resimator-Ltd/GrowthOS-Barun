-- How long the agents worked on a task: the sum of the times in which one of them was at it. Not the time
-- in the queue, during an emergency stop, or in which the task waits for the owner.
--
-- Nothing wrote `minutes` until here. Milliseconds, because many short turns would each lose half a
-- minute.

alter table app.tasks rename column minutes to worked_ms;
alter table app.tasks
  alter column worked_ms type bigint,
  -- Since when `at_work` is at it. Empty when nobody is.
  add column at_work_since timestamptz;
grant update (at_work_since) on app.tasks to growthos_app;
