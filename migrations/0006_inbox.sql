-- What the inbox tells the owner (step 1.6).

-- The words after an answer, written before it, so that the page never makes any up. The short ones
-- are for the list. No question was asked before this, so none is without them.
alter table app.questions
  add column yes_short text not null check (app.says_something(yes_short)),
  add column yes_text text not null check (app.says_something(yes_text)),
  add column no_short text not null check (app.says_something(no_short)),
  add column no_text text not null check (app.says_something(no_text)),
  -- What came of the same question before. Empty when it was never asked.
  add column last_time text check (app.says_something(last_time));
create index on app.questions (workspace_id, state, answered_at) where replaced_at is null;

-- A question can be about a team without a business, such as the idea factory.
alter table app.teams
  -- What it is about, in a few words.
  add column note text check (note <> ''),
  -- Empty until something measured it, as for a business.
  add column health text check (health in ('good', 'watch', 'act'));
