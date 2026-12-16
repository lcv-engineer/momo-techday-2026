---
name: research
description: Research inside this repo before answering a question about Thủ quỹ AI or changing its code. Use when asked how something works, where a feature lives, why the code does X, or before any change: reads README, business-logic (BL) and tech-spec (TS), finds the code, and reports with sources, separating verified from inferred.
---

# Research (Thủ quỹ AI)

Find out what is true in this repo before answering or changing anything. Never answer from memory.

## Steps

1. **Map the area.** Read the matching rows of `README.md`: "Sản phẩm làm gì" (5 phases, `trips.phase`), "Kiến trúc", "Tìm code theo tính năng" (API / store / worker / component per feature), "Dữ liệu chính" (tables).
2. **Read the rules.** Search `business-logic-thu-quy-ai.md` (BL) for the feature and for dated decisions ("quyết định dd/mm"). Search `tech-spec-thu-quy-ai.md` (TS) for data, API, jobs (TS §5 agent routes, §6 API, §7 worker). A later dated decision overrides an older section: say which one you used.
3. **Read the code.** Start from `crates/api/src/routes/mod.rs` for routes, `crates/worker/src/jobs/mod.rs` for jobs, `web/src/lib/api.ts` for web types. Each Rust file starts with a `//!` comment that points to its BL/TS section. Follow calls down the layers: `api`/`worker` → `store` → `domain`; `ai` never writes data.
4. **Check the data.** Table shapes live in `migrations/0001…` (newest wins; migrations are append-only).
5. **External facts only when needed** (prices, regulations, other products): use the `deep-research` skill or a web search, and cite the source. Never mix them up with repo facts.

## Report

- Answer first, in the user's language.
- Every claim carries its source: `BL §7.5`, `TS §6`, `quyết định 03/12`, or a clickable `path:line`.
- Label each point **verified** (read in code/docs or run), **inferred** (deduced, not read directly) or **not verified**.
- If BL, TS and code disagree, say so in one line with both sources; do not pick silently.
- If the question needs a design choice that BL/TS do not settle, stop and hand over to the `spec-clarify` skill.
