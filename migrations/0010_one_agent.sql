-- What the page of one agent needs: since when it is paused, and that auditors stand under no manager.

alter table app.agents add column paused_at timestamptz;

-- Row security would hide every row from whoever owns the table, and the changes below would do nothing.
alter table app.agents no force row level security;
update app.agents set paused_at = now() where state = 'paused';
-- R-10. The names are those of the glossary, however they are written.
update app.agents set reports_to = null
  where lower(btrim(role)) in ('guard', 'checker', 'security reviewer');
alter table app.agents force row level security;

alter table app.agents
  add constraint paused_has_a_time check ((state = 'paused') = (paused_at is not null)),
  add constraint auditors_report_to_the_owner
    check (lower(btrim(role)) not in ('guard', 'checker', 'security reviewer')
           or reports_to is null);
