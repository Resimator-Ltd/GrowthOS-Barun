# CI/CD

The checks on every push exist since step 0.6: `.github/workflows/ci.yml`. The parts about staging,
production and scheduled jobs are built in step 0.8 and later.

## On every push and pull request

One workflow, jobs in parallel. Every job must be green to merge. Each runs one command of the
`justfile` with the same name, so a failure can be repeated on a developer's machine. The exception
is `secrets`, which runs `scripts/secrets.sh`, what `just secrets` runs.

| Job | Does | Fails when |
| --- | --- | --- |
| `secrets` | Scans the diff and the history of the branch | Any finding |
| `backend` | Format check, lint with warnings as errors, all Rust tests against a real Postgres. The check that prepared queries match the migrations comes with the first prepared query | Any step fails |
| `types` | The compile-fail tests, and a release build without code that is only for tests. It finds the test-only approval of D3 by its feature, and a compile-fail test shows that the feature is what guards it | The release binary contains it |
| `frontend` | Type check, lint, unit and screen tests, production build | Any step fails |
| `contract` | Regenerates the OpenAPI document and the TypeScript client and compares with what is committed | They differ |
| `rules` | Lists product rules whose phase has shipped and that have no test | The list is not empty |
| `e2e` | Starts the api, the worker and the page, runs the journey tests with the accessibility check | Any journey fails |
| `deps` | Audits Rust and JavaScript dependencies, checks the licences of the Rust ones | A high finding (advisory until the first clean run, then blocking) |

## On merge to `main`

1. Build one container image, tagged with the commit.
2. Produce a list of what is inside it.
3. Deploy to staging, run migrations, run a smoke test against the real address.

## Release to production

- A tag on `main`, then a manual approval by the owner in the pipeline.
- Migrations run before the new code starts. A migration that breaks the old code is not
  allowed: split it into add, move, switch, remove.
- The smoke test runs against production. A failure rolls back to the previous image.
- Database: point-in-time recovery on, and a restore tested once before the first real data.

## Scheduled

| When | Job |
| --- | --- |
| Nightly | Connector checks against sandboxes, with sandbox credentials only |
| Weekly | Dependency and image audit, secret scan of the full history. Opens tickets, fixes nothing. |

## Rules for the pipeline itself

- Actions are pinned by commit. Images are pinned by digest.
- Secrets live in the host's and the CI's secret stores. Production credentials are not
  available to pull requests.
- `main` is protected: no direct push, checks required. No approving review is required:
  see F6 in `docs/decisions-to-confirm.md`. The owner sets this in the
  repository settings (it cannot be done from code).
- A check that has never been seen to fail is not trusted. Each gate is broken once on purpose
  in phase 0, and the red run is linked in the plan.

## A public repository

The repository is public for now (Q5), so GitHub's hosted runners cost nothing. That changes
what the pipeline must refuse.

- Hosted runners only. Never a self-hosted runner on a public repository: a stranger's pull
  request would run code on it.
- A workflow started by a pull request gets no secret and a read-only token. Never use the
  `pull_request_target` event to build or test code from a pull request.
- The owner sets, in the repository settings: approval required before workflows run for
  outside contributors, `main` protected, and secret scanning with push protection on.
- Deploy jobs run only from `main`, in a protected environment that needs the owner's
  approval. Deploy secrets live in that environment and nowhere else.
- Logs are public. A job never prints a secret, a token, a host name or real data.
- The nightly connector checks use sandbox keys and never run for a pull request from a fork.

## Local hooks

`just hooks` installs a pre-commit hook: secret scan, format check. It is fast on purpose. The
full check is `just check`.

## Environments

| Name | Data | Who can reach it |
| --- | --- | --- |
| local | The example data from the brief | The developer |
| ci | Created and dropped per run | CI |
| staging | Example data, sandbox connections only | The owner |
| production | Real data, real connections | The owner |

A real key is never used outside production. A sandbox key is never used in production.
