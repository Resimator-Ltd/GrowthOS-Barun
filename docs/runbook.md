# Runbook

How Growth OS runs on a server of its own, and what to do when something is wrong. The host is Q4 in
`docs/decisions-to-confirm.md`. Never write an address, a name or a key into this file: the repository
is public.

## What runs where

| Part | Where | What it does |
| --- | --- | --- |
| `web` | The server, on its own network | HTTPS and its certificate, the page, limits for each visitor |
| `api` | The server, reachable only through `web` | Answers the browser |
| `worker` | The server, reachable by nobody | Runs jobs and agents |
| Database | The host's managed Postgres | Everything that is kept, with a way back to any minute |
| Mail | The mail service (F35) | Links to sign in |

`Dockerfile` makes two images. `deploy/compose.yml` runs them. `just rehearse` starts all of it on one
Linux machine, with a stand-in for the database and the mail, looks at it from the outside, and removes
it again. GitHub does the same for every push.

## The first time

The owner does these, because they are accounts, money, terms and keys:

1. Open the account at the host, and the one at the mail service.
2. Make a server with Ubuntu 24.04 and a managed Postgres 17, both in the same place in the EU.
3. Let the database accept the address of the server only.
4. Point a name, such as `staging.` and your domain, at the server.
5. Read the terms of Let's Encrypt, which gives out the certificates, and say yes or no to them.
   Without a yes nothing starts.

Then on the server:

1. Install Docker. Turn on automatic security updates. Let in only 80, 443 and SSH with a key.
2. Write `/etc/growthos/settings` with the names of `.env.example`. It belongs to `root`, mode 600:
   - `GROWTHOS_DATABASE_URL` ends with `?sslmode=verify-full&sslrootcert=/database-ca.pem`
   - `GROWTHOS_SMTP_URL` begins with `smtps://`
   - `GROWTHOS_ADDRESS` and `GROWTHOS_TRUSTED_PROXIES` are not in it, `compose.yml` sets them
3. Save the host's own authority for the database as `/etc/growthos/database-ca.pem`, mode 644.
4. Set `GROWTHOS_HOST`, both images by digest, and `GROWTHOS_ACME_TERMS=accept_terms_of_service` once
   the owner said yes. Then `docker compose --file deploy/compose.yml up --detach`.
5. From another machine: `just smoke https://ADDRESS`. It must end with "All is well."

## Check once on a new host

- The database user may make a role. The first start does, and it says so if it may not.
- The search for words in the log depends on the locale of the database. Run `just test-one gate_store`
  against a scratch database there.
- Mail goes out. Some hosts close its ports for new accounts.
- A restore, see below.

## A restore

To do once before the first real data, and to write down here with its date and how long it took:

1. Note the time. Then change the look in the app, so that there is something to lose.
2. In the host's panel, restore the database to the noted minute. That makes a second database.
3. Point `GROWTHOS_DATABASE_URL` at the second one and start `api` again.
4. The look must be the old one. Then go back to the first database and remove the second.

Not done yet: it needs the host.

## When something is wrong

| What you see | Look at | Then |
| --- | --- | --- |
| The page does not open at all | `docker compose ps`, then the log of `web` | A certificate that could not be had names the reason there |
| "Connection lost" on every page | The log of `api` | It names the setting that is missing or wrong, never its value |
| "a database on another machine needs sslmode=verify-full" | `GROWTHOS_DATABASE_URL` | Add it. Do not go around it |
| "invalid peer certificate" | `database-ca.pem` and the name of the database | The file must be the host's, and the name the one in its panel |
| No mail arrives | The log of `api`, then the panel of the mail service | |
| Something broke with a new version | | Set the image back to the digest before it, and `up --detach` |
