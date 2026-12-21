---
name: spec-clarify
description: Write a short spec and clarify open decisions before coding a feature or behavior change in Thủ quỹ AI. Use when the user asks for a new feature, a change in behavior, UX, data shape, naming, defaults or prompt wording, or says "spec", "đặc tả", "làm rõ". Asks one question at a time for anything BL/TS do not settle, then records the decision.
---

# Spec and clarification (Thủ quỹ AI)

Settle what to build before writing code. CLAUDE.md rule: if naming, behavior, data shape, UX, a default, scope or prompt wording is not settled by BL, TS or the user, ask. "A little unsure" counts as unsure.

## Steps

1. **Research first.** Run the `research` skill on the area so the spec rests on what BL, TS and the code say today.
2. **Draft the spec** (in chat, short, in the user's language) with this outline:
   - **Mục tiêu**: what the user can do afterwards, one or two sentences.
   - **Giai đoạn**: which `trips.phase` (planning, collecting, pre_trip, traveling, settling/closed) or occasion fund it applies to.
   - **Luật áp dụng**: BL/TS sections and dated decisions it relies on.
   - **Chạm tới**: API route (`crates/api/src/routes/`), store (`crates/store/src/`), pure rule (`crates/domain/src/`), job (`crates/worker/src/jobs/`), AI route (`crates/ai/src/`), component (`web/src/components/`), types in `web/src/lib/api.ts`.
   - **Dữ liệu**: tables and columns; a new migration if needed (never edit an old one).
   - **Tiền**: if money moves, how it keeps the README rules: AI never touches money, double-entry ledger via `store::execute_transfer`, Σ member balances = fund left (BL §7.7), sandbox clock (`ctx.session.now()` / `job.now`), state errors as 409 with a user-facing Vietnamese sentence.
   - **Kiểm**: unit tests in `domain`, the steps to add to `scripts/smoke.sh`, what to click in the demo.
   - **Câu hỏi mở**: every point marked as not settled.
3. **Clarify, one question at a time.** For each open point, ask one specific question with 2–4 concrete options and say which you recommend and why (cite BL/TS when they lean one way). Wait for the answer before the next question. Do not fill a gap with your own default.
4. **Record the decision.** When the user settles something not yet in BL, propose the exact text to add to `business-logic-thu-quy-ai.md` with today's date ("quyết định dd/mm"), and the code comment that will point to it. Edit BL only after the user agrees.
5. **Hand over.** Show the final spec with no open questions left, and implement only after the user says go.

## Do not

- Invent prices, limits, timings or texts that BL/TS do not give.
- Ask several questions in one message, or ask what is already written in BL, TS, README or `.claude/harness.config.md`.
