-- Norway, Iceland, Liechtenstein and Switzerland count as in the EU since the owner's answer of 30 December 2026 (F24). A
-- Mistral that was connected before says the wrong place. Its models still see no personal data until its key is replaced,
-- because only then the owner reads what has to be turned off at Mistral first. Owned by `connect`.

-- Row security would hide every row from whoever owns the table, and the changes below would do nothing.
alter table app.providers no force row level security;
alter table app.models no force row level security;
update app.models m set hosted_in_eu = true, allowed_for_personal_data = false
  from app.providers p
 where p.id = m.provider_id and p.name = 'Mistral' and not p.hosted_in_eu;
update app.providers set hosted_in_eu = true where name = 'Mistral' and not hosted_in_eu;
alter table app.models force row level security;
alter table app.providers force row level security;
