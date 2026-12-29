-- For the tasks that were finished in a month, on the page of costs. Tasks grow without end.
create index on app.tasks (workspace_id, finished_at) where state = 'done';
