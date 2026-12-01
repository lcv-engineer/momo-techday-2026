"use client";

import { useState } from "react";

import { AgentReply, funds, Sandbox, vnd } from "@/lib/api";
import { ActionNote, useAction } from "@/lib/useAction";

type Confirm = Extract<AgentReply, { type: "kickoff_confirm" }>;

/** "Vừa budget" (BL §7.4, quyết định 01/12): dự toán không vượt budget quá 20%. */
const OVER_BUDGET = 1.2;
const MAX_SUGGESTIONS = 3;
const MONTHS = Array.from({ length: 12 }, (_, i) => i + 1);
const DAYS = Array.from({ length: 14 }, (_, i) => i + 1);

/**
 * Agent hỏi lại khi lên kèo, chỉ những gì câu chưa rõ: điểm đến (gợi ý điểm vừa budget), số ngày trong khoảng,
 * khi nào đi, ai đi, budget cho ai. Bấm xong gọi thẳng `POST /trips`, không qua Router.
 */
export function KickoffConfirm({
  reply,
  sandbox,
  as,
  onCreated,
}: {
  reply: Confirm;
  sandbox: Sandbox;
  as: string;
  onCreated: (fundId: string) => void;
}) {
  const [picked, setPicked] = useState<string[]>(reply.members.map((m) => m.id));
  const [scope, setScope] = useState(reply.budget_scope);
  const [days, setDays] = useState<number | null>(reply.form.days);
  const [months, setMonths] = useState<number | null>(reply.form.depart_in_months);
  const [destination, setDestination] = useState(reply.form.destination);
  const [budgetText, setBudgetText] = useState("");
  const a = useAction();

  const askDestination = reply.form.destination === "";
  const askBudget = reply.budget === null;
  const typed = Number(budgetText.replace(/\D/g, ""));
  const budget = reply.budget ?? (typed > 0 ? typed : null);
  const going = reply.ask_people ? picked.length : reply.members.length;
  const perPerson =
    budget === null ? null : scope === "per_person" ? budget : scope === "total" ? budget / Math.max(going, 1) : null;
  const options =
    perPerson === null || days === null
      ? []
      : reply.suggestions
          .flatMap((s) => s.estimates.filter((e) => e.days === days).map((e) => ({ destination: s.destination, est: e.per_person })))
          .filter((o) => o.est <= perPerson * OVER_BUDGET)
          .sort((x, y) => Math.abs(perPerson - x.est) - Math.abs(perPerson - y.est))
          .slice(0, MAX_SUGGESTIONS);

  const toggle = (id: string) =>
    setPicked((p) => (id === as ? p : p.includes(id) ? p.filter((x) => x !== id) : [...p, id]));

  const submit = () =>
    a.run(async () => {
      const r = (await funds.kickoff(sandbox, as, {
        ...reply.form,
        destination,
        days: days ?? 0,
        depart_in_months: months ?? 0,
        split_mode: reply.form.split_mode ?? undefined,
        budget_per_person: scope === "per_person" ? (budget ?? 0) : undefined,
        budget_total: scope === "total" ? (budget ?? 0) : undefined,
        member_ids: reply.ask_people ? picked : [],
      })) as { fund_id: string };
      onCreated(r.fund_id);
      return r;
    }, "Đã lên kế hoạch. Cả nhóm vote ở tab Kế hoạch nhé.");

  const ready =
    budget !== null && scope !== null && picked.length > 0 && days !== null && months !== null && destination !== "";

  return (
    <div className="space-y-2 rounded-xl border border-neutral-200 p-2 text-sm">
      {reply.ask_people && (
        <div>
          <p className="text-xs font-medium">Ai đi chuyến này?</p>
          {reply.members.map((m) => (
            <label key={m.id} className="flex items-center gap-2">
              <input type="checkbox" checked={picked.includes(m.id)} disabled={m.id === as} onChange={() => toggle(m.id)} />
              {m.name}
              {m.id === as && " (bạn)"}
            </label>
          ))}
        </div>
      )}
      {askBudget && (
        <label className="block">
          <span className="text-xs font-medium">Budget (đồng)</span>
          <input
            className="mt-1 w-full rounded border border-neutral-200 p-1"
            inputMode="numeric"
            placeholder="VD: 3000000"
            value={budgetText}
            onChange={(e) => setBudgetText(e.target.value)}
          />
          {reply.budget_hint !== null && (
            <span className="text-xs text-neutral-500">Mình đọc là {vnd(reply.budget_hint)}, bạn gõ lại cho chắc nhé.</span>
          )}
        </label>
      )}
      {reply.budget_scope === null && (
        <div>
          <p className="text-xs font-medium">{budget === null ? "Budget là:" : `Budget ${vnd(budget)} là:`}</p>
          <div className="mt-1 flex gap-2">
            <button className={scope === "total" ? "btn-primary" : "btn-ghost"} onClick={() => setScope("total")}>
              Cho cả nhóm
            </button>
            <button className={scope === "per_person" ? "btn-primary" : "btn-ghost"} onClick={() => setScope("per_person")}>
              Mỗi người
            </button>
          </div>
        </div>
      )}
      {reply.day_choices.length > 1 && (
        <div>
          <p className="text-xs font-medium">Đi mấy ngày?</p>
          <div className="mt-1 flex flex-wrap gap-2">
            {reply.day_choices.map((d) => (
              <button key={d} className={days === d ? "btn-primary" : "btn-ghost"} onClick={() => setDays(d)}>
                {d} ngày
              </button>
            ))}
          </div>
        </div>
      )}
      {reply.day_choices.length === 0 && (
        <label className="block">
          <span className="text-xs font-medium">Đi mấy ngày?</span>
          <select
            className="mt-1 w-full rounded border border-neutral-200 p-1"
            value={days ?? ""}
            onChange={(e) => setDays(e.target.value ? Number(e.target.value) : null)}
          >
            <option value="">Chọn…</option>
            {DAYS.map((d) => (
              <option key={d} value={d}>
                {d} ngày
              </option>
            ))}
          </select>
        </label>
      )}
      {askDestination && (
        <div>
          <p className="text-xs font-medium">Điểm đến</p>
          {perPerson === null || days === null ? (
            <p className="text-xs text-neutral-500">Chọn budget, budget cho ai và số ngày để xem điểm vừa budget.</p>
          ) : options.length === 0 ? (
            <p className="text-xs text-neutral-500">Chưa có điểm nào vừa {vnd(Math.round(perPerson))}/người.</p>
          ) : (
            <div className="mt-1 space-y-1">
              {options.map((o) => (
                <button
                  key={o.destination}
                  className={`${destination === o.destination ? "btn-primary" : "btn-ghost"} w-full justify-between`}
                  onClick={() => setDestination(o.destination)}
                >
                  {o.destination} · ~{vnd(o.est)}/người (ước tính)
                </button>
              ))}
            </div>
          )}
        </div>
      )}
      {reply.form.depart_in_months === null && (
        <label className="block">
          <span className="text-xs font-medium">Khi nào đi?</span>
          <select
            className="mt-1 w-full rounded border border-neutral-200 p-1"
            value={months ?? ""}
            onChange={(e) => setMonths(e.target.value ? Number(e.target.value) : null)}
          >
            <option value="">Chọn…</option>
            {MONTHS.map((m) => (
              <option key={m} value={m}>
                {m} tháng nữa
              </option>
            ))}
          </select>
        </label>
      )}
      <button className="btn-primary w-full" disabled={a.busy || !ready} onClick={submit}>
        Lên kế hoạch cho {going} người
      </button>
      <ActionNote message={a.message} />
    </div>
  );
}
