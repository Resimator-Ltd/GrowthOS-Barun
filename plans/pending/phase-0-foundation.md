# Phase 0: Foundation

Status: approved by the owner on 27 December 2026, with the changes F1 to F4 in
`docs/decisions-to-confirm.md`. F5 and F6 there settle what an unbuilt page shows
and how `main` is protected. Still to come from him: the host (Q4) before step 0.8.

Rules proven in this phase: none. They begin with phase 1.

Goal: a repository where every later step can be done test-first and checked by one command,
and a staging address where the owner signs in and sees the empty shell.

## Always / Never

- Always: one step per pull request, on a branch. The verification command of the step is run
  and its output is in the pull request.
- Always: read the current documentation of a crate or package before using it. Version
  numbers are chosen at the step, not copied from this plan.
- Always: every new dependency passes the intake checklist in `docs/quality/security.md`.
- Never: a screen or a state that is not in `design/`.
- Never: product features. No questions, agents or businesses in this phase.
- Never: a real key or real data outside production.

## Dependencies proposed for this phase

Names to verify against the registry at the step that adds them. Anything not on this list
needs the owner's yes.

- Rust: `axum`, `tokio`, `tower`, `tower-http`, `sqlx` (Postgres), `serde`, `serde_json`,
  `uuid`, `time`, `thiserror`, `tracing`, `tracing-subscriber`, `utoipa`, `utoipa-axum`,
  `sha2`, `rand`, `trybuild` (tests), one mail client crate chosen in step 0.5.
- JavaScript: `react` 18, `react-dom` 18, `@types/react` 18, `@types/react-dom` 18,
  `typescript` 5.9 (not 7, see F4), `vite`, `@vitejs/plugin-react`, `@tanstack/react-router`,
  `@tanstack/react-query`, `vitest`, `@testing-library/react`,
  `@testing-library/dom`, `jsdom`, `msw`, `@playwright/test`,
  `@axe-core/playwright`, `openapi-typescript`, `openapi-fetch`, `eslint`,
  `typescript-eslint`, `prettier` (F10).
- Tools: `just`, `docker compose`, `gitleaks`, `cargo-deny`.

## Steps

Order: 0.1, 0.4, 0.2, 0.3, 0.6, 0.5, 0.7, 0.8. Step 0.4 comes early because it is the riskiest.
CI (0.6) comes before sign-in (0.5), so the first security-sensitive code is checked by it.

### Step 0.1: Repository skeleton and one check command (Size: M)

- Acceptance criteria:
  - A Cargo workspace with the six crates of `docs/architecture/overview.md` and one binary
    with `api` and `worker` subcommands that start and stop cleanly.
  - `frontend/` with Vite, React 18 and TypeScript in strict mode, showing one empty page.
  - `just check` runs format, lint and tests for both sides and exits non-zero when any fails.
- Verification command: `just check; echo "EXIT=$?"`, then break one test on purpose and show
  the non-zero exit.
- Files likely touched: `Cargo.toml`, `crates/*`, `frontend/*`, `justfile`,
  `docker-compose.yml`, `.env.example`.
- Test seams: the binary's command line, the `just` commands.
- Blocked by: none.

### Step 0.2: Database, migrations and identity tables (Size: M)

- Acceptance criteria:
  - `store` owns the pool, the migrations and a helper that gives each test a fresh database.
  - The identity tables of `docs/architecture/data-model.md` exist, with `workspace_id`.
    Not `passkeys`: it comes in phase 1 (F2).
  - A test proves that a query written without `workspace_id` cannot be expressed through the
    store's public functions.
- Verification command: `just test-one store`
- Files likely touched: `crates/store/*`, `migrations/*`.
- Test seams: the store's public functions, against a real Postgres.
- Blocked by: 0.1.

### Step 0.3: API skeleton and the contract (Size: M)

- Acceptance criteria:
  - `GET /api/v1/health` answers. Errors are `application/problem+json` with `title` and
    `action` in plain English.
  - A route cannot be added without a guard: the router only accepts guarded routes. One
    compile-fail test proves it.
  - The OpenAPI document is generated from the Rust types, the TypeScript client from the
    document, and `just contract` fails when the committed client is stale.
- Verification command: `just contract; echo "EXIT=$?"`, then change one response field
  without regenerating and show the failure.
- Files likely touched: `crates/api/*`, `frontend/src/api/*`, `justfile`.
- Test seams: HTTP against the booted app, the generated client.
- Blocked by: 0.2.

### Step 0.4: The design system in the app (Size: M, the spike of D6)

- Acceptance criteria:
  - `tokens.css`, `bundle.css`, `bundle.js` and the fonts from `design/design-system/`
    (version `1798307564-7fa1`, the galaxy logo) are vendored unchanged under `frontend/vendor/growthos/`, with a note of the version.
  - A typed module exports the components from `window.GrowthOS` with the types of
    `components/index.d.ts`. Using a prop that does not exist fails the type check.
  - One page renders `Button`, `Question`, `Health` and `Sidebar` inside the `go` class, in
    day and night, in the browser and in a Vitest test.
- Verification command: `just test-one design-system` and a screenshot of the page beside the
  design system's own picture.
- Files likely touched: `frontend/vendor/growthos/*`, `frontend/src/ui/*`.
- Test seams: a rendered component in a unit test, the page in a browser.
- Blocked by: 0.1.
- If it fails: stop. Write what failed into `docs/decisions-to-confirm.md` under Q8 and ask
  the owner for the component source. Do not rebuild components.

### Step 0.5: Sign-in (Size: M, split if it grows)

- Frames: `R8-SignIn`, `R8-SignIn-Sent`, `R8-SignIn-Wrong`.
- Acceptance criteria:
  - `POST /auth/link` answers the same for every address, in the same time (Q10, settled).
    The two new lines of copy are in `docs/product/rules.md`, last section. A link is
    single-use and expires. The session cookie is `HttpOnly`, `Secure`, `SameSite=Strict`,
    and only its hash is stored.
  - Opening the emailed link does not use it. Pressing "Open the city" on the card it opens does.
    The card, the expired or used link, the email and the two errors follow F20. "Check your
    email" has no "Open the city" button.
  - A session ends 30 days after the last visit (F20). The screens use the day look only.
  - No password exists. "Use a passkey" is hidden until passkeys are built in phase 1 (F2).
  - The owner's address is a server setting. It is never committed.
  - A request that cannot be read, such as bad JSON, is answered as `problem+json` too. The client
    turns no answer, or one that is not ours, into the words of F20.
  - Requests without a session get 401 on every route except health and sign-in. Sign-in
    attempts are rate limited, with the same limit and the same error for every address (Q10).
- Verification command: `just test-one auth`, including a test that fails when the timing
  equalisation is removed.
- Files likely touched: `crates/api/src/auth/*`, `frontend/src/routes/sign-in/*`.
- Test seams: HTTP, with a fake mail sender and an injected clock.
- Blocked by: 0.3, 0.4. The mail service is chosen in this step from ones with EU sending,
  an API and signed webhooks, and put to the owner (Q7). Local uses a mail catcher.
- Trigger path: second review.

### Step 0.6: CI (Size: S)

- Acceptance criteria:
  - The jobs of `docs/quality/ci-cd.md` run on every push. Actions are pinned by commit. The check
    for the test-only approval feature joins the `types` job in step 1.2, when the feature exists.
  - Each gate has been seen red once, on purpose, and the run is linked below.
- Verification command: a green run on a pull request, and the list of red runs.
- Files likely touched: `.github/workflows/*`, `deny.toml`.
- Test seams: the pipeline itself.
- Blocked by: 0.3, and the public repository existing (Q5). Follow "A public repository" in
  `docs/quality/ci-cd.md`.

### Step 0.7: The shell, the word catalogue and the example data (Size: M)

- Frames: the menu and header as they appear in `R1-Overview-FirstDay`, in day and night.
- Acceptance criteria:
  - The fixed menu with its routes, the day and night look, and the "Connection lost" state.
    The whole menu is shown (F3, R-40). A page that is not built yet shows the words in F5.
  - While the page waits for the server it is not empty: nothing shows for that yet in step 0.5.
  - The "Connection lost" banner has no sentence about answers, an unknown web address opens
    Overview, and there is no sign out yet (F21).
  - The page behind the sign-in passes the accessibility check. It was empty until now, so the
    browser test does not look at it yet.
  - Every word on screen comes from `frontend/src/messages/en.ts`. A test fails on an
    exclamation mark, an emoji, a banned word or a button named "Cancel", "OK" or "Submit"
    (R-37, R-38).
  - One seed file holds the brief's example data, loaded in local and staging only.
    Loading it waits for step 1.0, which makes the first tables it fits. Until then only tests may use
    it, and a check of the page for production fails otherwise.
- Verification command: `just test-one words` and `just e2e shell`
- Files likely touched: `frontend/src/shell/*`, `frontend/src/messages/*`, `seed/*`.
- Test seams: rendered shell, the catalogue file, a browser run.
- Blocked by: 0.4, 0.5.

### Step 0.8: Staging (Size: M)

- Acceptance criteria:
  - A merge to `main` deploys to staging, runs migrations and a smoke test.
  - The owner signs in on the staging address.
  - The host's proxy is named in `GROWTHOS_TRUSTED_PROXIES`, and a request with a made-up
    `X-Forwarded-For` is seen as coming from its real address. The proxy has its own limits on
    connections and time, for each visitor. It keeps an unused connection to the api for less than
    15 seconds, because the api closes it then.
  - A database restore to a point in time has been done once and written down.
- Verification command: the smoke test's output against the staging address.
- Files likely touched: `Dockerfile`, `.github/workflows/deploy.yml`, `docs/runbook.md`.
- Test seams: the deployed address.
- Blocked by: 0.6, 0.7, and the owner naming the host (Q4, not decided yet).
- Trigger path: second review.

## Decision log

| Decision | Chosen option | Why |
| --- | --- | --- |
| Passkey in phase 0 | No, phase 1 (F2, 27 December) | No frame shows how one is added, and it belongs to a web address that is not chosen yet. |
| Menu shows only built routes | No, the whole menu (F3, 27 December) | The owner's choice. R-40 says the menu is fixed. |
| CI before sign-in | Yes (27 December) | Sign-in is on a trigger path, so the checks should exist first. |
| Spike before sign-in screens | Yes | Every screen depends on D6. |

## Not yet specified

- The host: the owner names it later (Q4). The mail service: chosen in step 0.5 (Q7).
- Where the master key for secrets lives: decided with the host, needed in phase 3.
- The first-day steps (`R8-FirstDay` and after): they connect a tool and start a business, so
  they are built in phases 2 and 3.

## Progress

| Step | Status | Pull request | Verified by |
| --- | --- | --- | --- |
| 0.1 Skeleton | Done | [2](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/2) | `just check` exits 0. Five deliberate breaks each made it exit non-zero. |
| 0.2 Database | Done | [6](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/6) | `just test-one store` exits 0. Fifteen guards removed one at a time, each caught by a test. |
| 0.3 API and contract | Done | [8](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/8) | `just contract` exits 0, and 1 after a field is renamed without `just client`. |
| 0.4 Design system | Done | [3](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/3) | `just test-one design-system` and `just check` exit 0. The second runs the type check. The previews compared by pixel, day and night: see D6. |
| 0.5 Sign-in, the server | Done | [10](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/10) | `just test-one auth` exits 0. Thirty-three protections removed one at a time, each caught by a test. An answer that waits for the mail or for the database is one of them. |
| 0.5 Sign-in, the screens | Done | [11](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/11) | `just test-one sign-in` and `just e2e` exit 0. A browser test signs in by keyboard with the link from a real mail. Beside the frames: `docs/evidence/step-0.5-sign-in.jpg`. |
| 0.6 CI | Done | [9](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/9) | [All eight jobs green](https://github.com/Resimator-Ltd/GrowthOS-Barun/actions/runs/52186471617). [All eight red on purpose](https://github.com/Resimator-Ltd/GrowthOS-Barun/actions/runs/52186563561), each for its own planted fault. |
| 0.7 Shell, words, data | Done | [12](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/12) | `just test-one words` and `just e2e shell` exit 0. Beside the frames: `docs/evidence/step-0.7-shell.jpg`. The example data is one checked file, `seed/example.json`. There is no table to load it into before step 1.0. |
| 0.8 Staging, without a host | Ready, waits for the owner (F38) | [19](https://github.com/Resimator-Ltd/GrowthOS-Barun/pull/19) | `just rehearse browser` exits 0: the real images, HTTPS, an encrypted database without administrator rights, the worker, the example data, every browser journey but the one of a question, twelve tries under made-up addresses, 400 requests at once, a restart. Five faults in the front door were each caught. |
| 0.8 Staging, on the host | Waits for the host (Q4) and the mail account (F35) | | |
