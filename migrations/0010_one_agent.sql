-- What the page of one agent needs: since when it is paused, and that auditors stand under no manager.

alter table app.agents
  add column paused_at timestamptz,
  add constraint paused_has_a_time check (paused_at is null or state = 'paused'),
  -- R-10. The names are those of the glossary.
  add constraint auditors_report_to_the_owner
    check (role not in ('Guard', 'Checker', 'Security reviewer') or reports_to is null);
