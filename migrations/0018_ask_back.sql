-- The owner asks an agent before answering its question.

alter table app.answers add column question_id uuid;
alter table app.answers
  add foreign key (workspace_id, question_id) references app.questions (workspace_id, id),
  -- Only whoever asked it is asked back.
  add constraint who_asked_answers check (question_id is null or asked_agent_id is not null);
create index on app.answers (workspace_id, question_id);
