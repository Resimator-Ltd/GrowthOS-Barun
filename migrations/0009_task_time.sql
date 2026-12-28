-- How long the agents worked on a task: the sum of its tries, without the time in between and without
-- the time it waited for the owner.
--
-- Nothing wrote `minutes` until here. Seconds, because many short turns would each lose half a minute.

alter table app.tasks rename column minutes to worked_seconds;
alter table app.tasks
  -- Since when the work goes on now. Empty while it does not.
  add column running_since timestamptz;
update app.tasks set running_since = started_at where state = 'running';
grant update (running_since) on app.tasks to growthos_app;
