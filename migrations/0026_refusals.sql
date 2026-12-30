-- A model that does not want to do something would say so again, and cost the same again (R-26). So the call that it refused
-- says it. Owned by `runtime`.
alter table app.model_calls
  add column refused boolean not null default false,
  -- With what it cost, or with the most that it can cost.
  add constraint a_refusal_is_over check (not refused or state in ('answered', 'unsure'));
grant update (refused) on app.model_calls to growthos_app;
