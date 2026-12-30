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

Then on the server, once:

1. Install Docker with its compose plugin, 2.30 or newer. Turn on automatic security updates. Let in
   only 80, 443 and SSH with a key.
2. Write `/etc/growthos/settings`, which belongs to `root`, mode 600. One `NAME=value` in a line, without
   quotes, with these names of `.env.example`:
   - `GROWTHOS_DATABASE_URL`, which ends with `?sslmode=verify-full&sslrootcert=/database-ca.pem`. Signs
     such as `@` or `/` in the password are written as `%40` and `%2F`
   - `GROWTHOS_PUBLIC_URL`, which begins with `https://`
   - `GROWTHOS_OWNER_EMAIL` and `GROWTHOS_MAIL_FROM`
   - `GROWTHOS_SMTP_URL`, which begins with `smtps://`

   `GROWTHOS_ADDRESS` and `GROWTHOS_TRUSTED_PROXIES` are not in it, because `compose.yml` sets them.
3. Save the host's own authority for the database as `/etc/growthos/database-ca.pem`, mode 644.
4. Make the folder of the master key, which opens the vault. It belongs to the user of the program, and nobody else may look into
   it:

   ```bash
   install --directory --mode 700 --owner 65532 --group 65532 /etc/growthos/keys
   ```

5. Make the folder `/srv/growthos` and write `/srv/growthos/.env`, which compose reads by itself:

   ```
   GROWTHOS_HOST=the name of step 4 above, without https
   GROWTHOS_ACME_TERMS=accept_terms_of_service
   GROWTHOS_PROGRAM_IMAGE=growthos-program:COMMIT
   GROWTHOS_WEB_IMAGE=growthos-web:COMMIT
   ```

   The second line only once the owner said yes to the terms.
6. Bring the first version there, as the next part says, but before the first `docker compose up` make the master key. It
   is written into the folder and shown nowhere:

   ```bash
   cd /srv/growthos && docker compose run --rm --no-deps key new-master-key /keys/master-key
   ```

7. Keep a copy of the file `/etc/growthos/keys/master-key` apart from the server, the database and their backups, for example as a file in a
   password manager. Never open, print or send it. Without it every provider has to be connected again.

## A new version

The pipeline will do this from `main` once the host is known. Until then it is done by hand, from a
clean checkout of the commit on `main`:

```bash
commit=$(git rev-parse --short HEAD)
docker build --platform linux/amd64 --target program --tag growthos-program:$commit .
docker build --platform linux/amd64 --target web --tag growthos-web:$commit .
docker save growthos-program:$commit growthos-web:$commit | gzip | ssh SERVER 'gunzip | docker load'
scp deploy/compose.yml SERVER:/srv/growthos/compose.yml
```

The platform is that of the server, `linux/arm64` for one with ARM processors. Without it, a Mac builds
images that an ordinary server cannot start. Building for another platform takes longer.

On the server, write the commit into both images in `/srv/growthos/.env`, and then:

```bash
cd /srv/growthos && docker compose up --detach
```

The program brings the tables up to date before it answers. From another machine,
`just smoke https://ADDRESS` must end with "All is well."

`docker compose up --detach` also takes a changed setting. `docker compose restart` does not: it starts
again with the old ones. Every `docker compose` command on the server is given in `/srv/growthos`.

## A new master key

When somebody may have seen the old one:

```bash
docker compose run --rm key change-master-key
docker compose restart api worker
```

Everything in the vault stays, and opens only with the new one. When the command is interrupted, the same command finishes it. Keep a copy of
the new file as above. A backup of the database from before needs the old one, so keep that as long as those backups.

## A provider of models

The owner connects one in the app: Settings, "Costs and access". The key is typed there and nowhere else, never in a setting on the
server. The program must be able to reach the provider's address, which `docs/architecture/integrations.md` names.

## Example data, on staging only

Once, after the first start, with `seed/example.json` beside `compose.yml` in `/srv/growthos`:

```bash
docker compose run --rm --env GROWTHOS_EXAMPLE_DATA=yes example
```

A database that has a business stays as it is. A new, empty one of production has nothing but this
sentence to protect it: never run this there.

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
3. Point `GROWTHOS_DATABASE_URL` in `/etc/growthos/settings` at the second one, then
   `docker compose up --detach`. The name in the certificate is the one of the second database.
4. The look must be the old one. Then go back to the first database in the same way, see that the look is
   the new one, and remove the second.

Not done yet: it needs the host.

## When something is wrong

| What you see | Look at | Then |
| --- | --- | --- |
| The page does not open at all | `docker compose ps`, then `docker compose logs web` | A certificate that could not be had names the reason there |
| "Connection lost" on every page | `docker compose logs api` | It names the setting that is missing or wrong, never its value |
| "a database on another machine needs sslmode=verify-full" | `GROWTHOS_DATABASE_URL` | Add it. Do not go around it |
| "invalid peer certificate" | `database-ca.pem` and the name of the database | The file must be the host's, and the name the one in its panel |
| "GROWTHOS_MASTER_KEY_FILE" in the log | `/etc/growthos/keys` | The file is missing, others may read it, or it is not the one of this database. Put the right one back. Never make a new one for a database that is in use |
| No mail arrives | The log of `api`, then the panel of the mail service | |
| Something broke with a new version | | Write the commit before it into both images in `.env`, then `docker compose up --detach` |
