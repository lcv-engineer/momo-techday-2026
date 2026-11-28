# momo-techday-2026 (Thủ quỹ AI) — rules for every coding task

Applies to any code, however small (a fix, a refactor, a script, a test, a config change, a doc that describes code).

## Always use the skills set

Before writing or changing anything, load these with the Skill tool and follow them:

1. **`core:no-hallucination`** — always. Read before relying, verify every name, never invent data, label what is verified, inferred, or not verified.
2. **`core:ponytail`** — always. The smallest change that fully solves the task.
3. **`core:security-audit`** — whenever the change touches authentication or authorization, user input, file uploads, network calls, secrets or env vars, database queries, or dependencies.
4. **`core:git-account`** — before any `git commit`, `git push`, branch, or `gh` command.
5. **`core:branch-and-run-local`** — before any branch is created or switched, and whenever the user says "run local".

Say which skills you applied when you report. Do not skip a skill because the task looks small.

## Ask, don't guess design decisions

`no-hallucination` covers facts; this covers choices. If naming, behavior, data shape, UX, a default, scope, or prompt wording is not settled by `business-logic-thu-quy-ai.md`, `tech-spec-thu-quy-ai.md` or the user, stop and ask (one specific question at a time) before implementing. "A little unsure" counts as unsure.

## Config

Account, dev branch per repo and the "run local" recipe live in `.claude/harness.config.md`. Never ask the user for what is written there.

## Reporting

End with what was verified (run or read, and how) and what was not. No "should work" for anything that was not run.
