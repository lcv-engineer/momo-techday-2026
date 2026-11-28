# Harness config

Read by the `git-account` and `branch-and-run-local` skills.

## Git
github_account: lcv-engineer
git_name: lcv-engineer
git_email: 317939469+lcv-engineer@users.noreply.github.com

## Branches
prod_branch: main

Dev branch per repo (new work is cut from this, PRs target it):
- momo-techday-2026: main

## Run local
Docker: `cp .env.example .env` (if `.env` is missing), then `docker compose up --build`. Postgres 16 on 5432
(app/app, db `chuyennham`), API on http://localhost:8080 (runs migrations itself), worker, web on http://localhost:3000.
Without Docker: `DATABASE_URL=postgres://app:app@localhost:5432/chuyennham`, `cargo run --bin api`, `cargo run --bin worker`,
`cd web && npm install && npm run dev` (`NEXT_PUBLIC_API_URL=http://localhost:8080`). No remote API: `LLM_PROVIDER=none`
(default) uses template text; `LLM_PROVIDER=anthropic` + `ANTHROPIC_API_KEY` or `LLM_PROVIDER=bedrock` turns Claude on.
Smoke test: `bash scripts/smoke.sh http://localhost:8080`.
