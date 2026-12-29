-- The public sites that agents may read for a business (F26). The owner lists them.

-- A name such as "example.com", as a browser would write it. No address, no number, and nothing to match
-- several names with.
create function app.are_sites(names text[]) returns boolean
  language sql immutable
  return names is not null and not exists (
    select from unnest(names) as name
     where name is null
        or length(name) > 253
        or name !~ '^([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z]([a-z0-9-]{0,61}[a-z0-9])$'
  );

alter table app.businesses
  add column sites text[] not null default '{}',
  add constraint sites_are_names check (app.are_sites(sites));
