"use client";

import { useEffect, useMemo, useState } from "react";

import { Icon } from "@/components/Icon";
import { AgentReply, CardCtx, funds, Sandbox, Trip, TripOptions, vnd } from "@/lib/api";
import { ActionNote, useAction } from "@/lib/useAction";

type Confirm = Extract<AgentReply, { type: "kickoff_confirm" }>;
type Options = Extract<TripOptions, { available: true }>;

/** "Vừa budget" (BL §7.4, quyết định 01/12): dự toán không vượt budget quá 20%. */
const OVER_BUDGET = 1.2;
const MAX_SUGGESTIONS = 3;
const MONTHS = Array.from({ length: 12 }, (_, i) => i + 1);
const DAYS = Array.from({ length: 14 }, (_, i) => i + 1);

const hhmm = (m: number) => `${String(Math.floor((m % 1440) / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
const hours = (min: number) => (min < 60 ? `${min} phút` : `${(min / 60).toFixed(min % 60 ? 1 : 0).replace(".", ",")} giờ`);

/**
 * Thẻ lên kèo bằng chat, hai tầng (gộp 02/12):
 * 1. Hỏi đúng phần câu chưa rõ (quyết định 01/12): ai đi, budget, budget cho ai, số ngày, điểm đến (gợi ý điểm vừa
 *    budget), khi nào đi. Agent luôn lấy đủ các thông tin này trước khi lên kế hoạch.
 * 2. Đủ thông tin thì hiện đề xuất (quyết định 02/12): lịch chuyến xe / máy bay, hạng chỗ ở và ăn uống, địa điểm kèm
 *    giá vé và thời gian; phần vừa budget tick sẵn, tổng cập nhật ngay. Bấm "Lên kế hoạch" → `POST /trips` với đúng
 *    lựa chọn, không qua Router; nhóm biểu quyết như cũ.
 */
export function KickoffConfirm({
  reply,
  sandbox,
  as,
  onCreated,
  onContext,
  patch,
}: {
  reply: Confirm;
  sandbox: Sandbox;
  as: string;
  onCreated: (fundId: string) => void;
  /** Báo số liệu thẻ cho khung chat, để agent trả lời câu hỏi về budget bằng số thật (02/12). */
  onContext?: (c: CardCtx | null) => void;
  /** Budget mới do agent đặt khi người dùng nhắn ("nâng budget lên 6 triệu mỗi người"); `n` đổi mỗi lần. */
  patch?: { budget: number; scope: "per_person" | "total"; n: number } | null;
}) {
  // Câu nói số người khác nhóm ("cho 4 người"): tick sẵn đúng số đó, gồm người lên kèo; người dùng đổi được.
  const [picked, setPicked] = useState<string[]>(() => {
    const all = reply.members.map((m) => m.id);
    if (!reply.ask_people || !reply.people_said) return all;
    return [as, ...all.filter((id) => id !== as)].slice(0, reply.people_said);
  });
  const [scopeState, setScope] = useState(reply.budget_scope);
  const [days, setDays] = useState<number | null>(reply.form.days);
  const [months, setMonths] = useState<number | null>(reply.form.depart_in_months);
  const [destination, setDestination] = useState(reply.form.destination);
  const [budgetText, setBudgetText] = useState("");
  // Budget agent đặt từ chat: thay budget của thẻ, tính lại phần tick sẵn.
  const [agentBudget, setAgentBudget] = useState<{ budget: number; scope: "per_person" | "total" } | null>(null);
  // "Nâng budget" trên thẻ: giữ nguyên lựa chọn, budget cả nhóm bằng tổng hiện tại (làm tròn lên 100k).
  const [raised, setRaised] = useState<number | null>(null);
  useEffect(() => {
    if (!patch) return;
    setAgentBudget({ budget: patch.budget, scope: patch.scope });
    setRaised(null);
  }, [patch]);
  const a = useAction();

  // Tầng 2: lựa chọn của điểm đến.
  const [opts, setOpts] = useState<TripOptions | null>(null);
  const [transport, setTransport] = useState<"bus" | "flight" | "train" | null>(reply.form.transport ?? null);
  const [stay, setStay] = useState(0);
  const [food, setFood] = useState(0);
  const [sights, setSights] = useState<string[]>([]);
  const [outTrip, setOutTrip] = useState<string | null>(null);
  const [backTrip, setBackTrip] = useState<string | null>(null);

  const askDestination = reply.form.destination === "";
  const askBudget = reply.budget === null;
  const typed = Number(budgetText.replace(/\D/g, ""));
  const scope = agentBudget?.scope ?? scopeState;
  const budget = agentBudget?.budget ?? reply.budget ?? (typed > 0 ? typed : null);
  const going = reply.ask_people ? picked.length : reply.members.length;
  const perPerson =
    budget === null ? null : scope === "per_person" ? budget : scope === "total" ? budget / Math.max(going, 1) : null;
  const budgetTotal = budget === null ? 0 : scope === "total" ? budget : budget * going;
  const effectiveTotal = raised ?? budgetTotal;
  const suggestions =
    perPerson === null || days === null
      ? []
      : reply.suggestions
          .flatMap((s) =>
            s.estimates.filter((e) => e.days === days).map((e) => ({ destination: s.destination, est: e.per_person })),
          )
          .filter((o) => o.est <= perPerson * OVER_BUDGET)
          .sort((x, y) => Math.abs(perPerson - x.est) - Math.abs(perPerson - y.est))
          .slice(0, MAX_SUGGESTIONS);

  const ready =
    budget !== null && scope !== null && picked.length > 0 && days !== null && months !== null && destination !== "";

  // Tầng 1 đủ → tải lựa chọn và phần tick sẵn; đổi số người, ngày, budget, điểm đến thì tính lại.
  useEffect(() => {
    if (!ready || days === null) return;
    let live = true;
    funds
      .tripOptions(sandbox, as, { destination, origin: reply.form.origin, days, people: going, budget_total: budgetTotal })
      .then((o) => {
        if (!live) return;
        setOpts(o);
        if (o.available) {
          setTransport((t) => t ?? o.recommended.transport);
          setStay(o.recommended.stay_tier);
          setFood(o.recommended.food_tier);
          setSights(o.recommended.sight_ids);
          setOutTrip(o.recommended.out_trip_id);
          setBackTrip(o.recommended.back_trip_id);
        }
      })
      .catch(() => live && setOpts(null));
    return () => {
      live = false;
    };
  }, [ready, sandbox, as, destination, reply.form.origin, days, going, budgetTotal]);

  const o = ready && opts?.available ? (opts as Options) : null;
  const calc = useMemo(() => {
    if (!o) return null;
    const tr = o.transport.find((t) => t.kind === transport) ?? o.transport[0];
    const legs = [o.trips.out.find((t) => t.id === outTrip), o.trips.back.find((t) => t.id === backTrip)];
    const legCost = legs[0] && legs[1] ? (legs[0].price + legs[1].price) * going : null;
    const st = o.stay.find((s) => s.tier === stay) ?? o.stay[0];
    const fd = o.food.find((f) => f.tier === food) ?? o.food[0];
    const chosen = o.sights.filter((s) => sights.includes(s.id));
    const sub =
      (legCost ?? (tr?.price ?? 0) * going) +
      (st?.price ?? 0) * going * o.nights +
      (fd?.price ?? 0) * going * o.days +
      chosen.reduce((s, x) => s + x.price * going, 0);
    const total = sub + Math.ceil((sub * o.buffer_pct) / 100);
    const used = chosen.reduce((s, x) => s + x.duration_min, 0) + o.travel_between_min * Math.max(0, chosen.length - o.days);
    const cap = (legs[0] && legs[1] ? windowCaps(legs[0], legs[1], o.days) : o.capacity_min).reduce((s, x) => s + x, 0);
    return { total, used, cap, over: total - effectiveTotal };
  }, [o, transport, stay, food, sights, going, effectiveTotal, outTrip, backTrip]);

  // Báo số liệu thẻ cho khung chat (agent trả lời câu hỏi về budget theo đúng số này).
  useEffect(() => {
    onContext?.(
      o && calc
        ? { destination: o.destination, people: going, budget_total: effectiveTotal, total: calc.total, scope: raised !== null ? "total" : scope }
        : null,
    );
  }, [o, calc, going, effectiveTotal, raised, scope, onContext]);

  // Về phần tick sẵn vừa budget (đổi phương tiện, chỗ ở, ăn uống rẻ hơn, bỏ bớt điểm đắt).
  const fitBudget = () => {
    if (!o) return;
    setRaised(null);
    setTransport(o.recommended.transport);
    setStay(o.recommended.stay_tier);
    setFood(o.recommended.food_tier);
    setSights(o.recommended.sight_ids);
    setOutTrip(o.recommended.out_trip_id);
    setBackTrip(o.recommended.back_trip_id);
  };

  const toggle = (id: string) => setPicked((p) => (id === as ? p : p.includes(id) ? p.filter((x) => x !== id) : [...p, id]));
  const toggleSight = (id: string) => setSights((s) => (s.includes(id) ? s.filter((x) => x !== id) : [...s, id]));
  // Đổi xe / máy bay: chọn sẵn chuyến rẻ nhất mỗi chiều của loại đó.
  const pickKind = (kind: "bus" | "flight" | "train") => {
    setTransport(kind);
    if (!o) return;
    setOutTrip(o.trips.out.find((t) => t.kind === kind)?.id ?? null);
    setBackTrip(o.trips.back.find((t) => t.kind === kind)?.id ?? null);
  };

  const submit = () =>
    a.run(async () => {
      const r = (await funds.kickoff(sandbox, as, {
        ...reply.form,
        destination,
        days: days ?? 0,
        depart_in_months: months ?? 0,
        split_mode: reply.form.split_mode ?? undefined,
        budget_per_person: raised === null && scope === "per_person" ? (budget ?? 0) : undefined,
        budget_total: raised !== null ? raised : scope === "total" ? (budget ?? 0) : undefined,
        member_ids: reply.ask_people ? picked : [],
        transport: transport ?? undefined,
        selection: o ? { sight_ids: sights, stay_tier: stay, food_tier: food, out_trip_id: outTrip, back_trip_id: backTrip } : undefined,
      })) as { fund_id?: string; text?: string };
      // Điểm đến chưa có dữ liệu: API trả "đang tra" thay vì kế hoạch.
      if (!r.fund_id) throw new Error(r.text ?? "Chưa lên được kế hoạch, thử lại sau ít phút.");
      onCreated(r.fund_id);
      return r;
    }, "Đã lên kế hoạch. Cả nhóm vote ở tab Kế hoạch nhé.");

  const tripRow = (t: Trip, on: boolean, pick: () => void) => (
    <button
      key={t.id}
      className={`mt-1 flex w-full items-center gap-2 rounded-lg border px-2 py-1.5 text-left text-xs ${on ? "border-brand-400 bg-brand-50" : "border-neutral-200"}`}
      onClick={pick}
    >
      {on ? <Icon name="circle-check" className="h-4 w-4 shrink-0 text-brand-600" /> : <span className="h-4 w-4 shrink-0 rounded-full border-2 border-neutral-300" />}
      <span className="w-[92px] shrink-0 font-semibold tabular-nums">
        {hhmm(t.depart_min)} → {hhmm(t.depart_min + t.duration_min)}
        {t.depart_min + t.duration_min >= 1440 && <sup className="font-normal text-neutral-500">+1</sup>}
      </span>
      <span className="min-w-0 flex-1 truncate">
        {t.name}
        <span className="block text-[11px] text-neutral-500">{hours(t.duration_min)}</span>
      </span>
      <span className="shrink-0 tabular-nums">{vnd(t.price)}</span>
    </button>
  );

  return (
    <div className="space-y-3 rounded-xl border border-neutral-200 bg-white p-3 text-sm">
      {/* Tầng 1: phần câu chưa rõ. */}
      {reply.ask_people && (
        <div>
          <p className="text-xs font-medium">Ai đi chuyến này?</p>
          {reply.members.map((m) => (
            <label key={m.id} className="flex items-center gap-2 text-xs">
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
          ) : suggestions.length === 0 ? (
            <p className="text-xs text-neutral-500">Chưa có điểm nào vừa {vnd(Math.round(perPerson))}/người.</p>
          ) : (
            <div className="mt-1 space-y-1">
              {suggestions.map((s) => (
                <button
                  key={s.destination}
                  className={`${destination === s.destination ? "btn-primary" : "btn-ghost"} w-full justify-between`}
                  onClick={() => setDestination(s.destination)}
                >
                  {s.destination} · ~{vnd(s.est)}/người (ước tính)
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

      {/* Tầng 2: đề xuất khi đã đủ thông tin. */}
      {!ready && <p className="text-[11px] text-neutral-500">Điền đủ phần trên để xem phương tiện, chỗ ở và địa điểm đề xuất.</p>}
      {o && (
        <>
          <p className="flex items-center gap-1.5 border-t border-neutral-100 pt-2 font-semibold">
            <Icon name="pin" className="h-4 w-4 text-brand-600" />
            {o.destination} · {o.days} ngày · {going} người
          </p>
          <div>
            <p className="text-xs font-medium">Phương tiện (từ {o.origin}, giá một chiều mỗi người · giá giả lập)</p>
            <div className={`mt-1 grid gap-1 ${o.transport.length > 2 ? "grid-cols-3" : "grid-cols-2"}`}>
              {o.transport.map((t) => (
                <button
                  key={t.kind}
                  className={`rounded-lg border px-2 py-1.5 text-xs ${transport === t.kind ? "border-brand-400 bg-brand-50 font-semibold" : "border-neutral-200"}`}
                  onClick={() => pickKind(t.kind)}
                >
                  {t.kind === "bus" ? "Xe" : t.kind === "train" ? "Tàu" : "Máy bay"}
                  {t.travel_min && <span className="font-normal text-neutral-500"> · {hours(t.travel_min)}</span>}
                  {o.recommended.transport === t.kind && (
                    <span className="ml-1 rounded-full bg-emerald-100 px-1.5 text-[10px] font-normal text-emerald-800">gợi ý</span>
                  )}
                </button>
              ))}
            </div>
            {[
              ["Chiều đi · ngày đầu", o.trips.out, outTrip, setOutTrip] as const,
              ["Chiều về · ngày cuối", o.trips.back, backTrip, setBackTrip] as const,
            ].map(([title, list, value, set]) => {
              const rows = list.filter((t) => t.kind === transport);
              return rows.length > 0 ? (
                <div key={title} className="mt-2">
                  <p className="text-[11px] font-medium uppercase tracking-wide text-neutral-400">{title}</p>
                  {rows.map((t) => tripRow(t, value === t.id, () => set(t.id)))}
                </div>
              ) : null;
            })}
            <p className="mt-1 text-[11px] text-neutral-500">Chọn chuyến xong, khi quỹ đủ tiền agent chuẩn bị đặt đúng chuyến này, chủ quỹ bấm xác nhận.</p>
          </div>
          {[
            ["Chỗ ở (mỗi người mỗi đêm)", o.stay, stay, setStay] as const,
            ["Ăn uống (mỗi người mỗi ngày)", o.food, food, setFood] as const,
          ].map(([title, levels, value, set]) => (
            <div key={title}>
              <p className="text-xs font-medium">{title}</p>
              <div className="mt-1 grid grid-cols-3 gap-1">
                {levels.map((l) => (
                  <button
                    key={l.tier}
                    className={`rounded-lg border px-1.5 py-1.5 text-center text-[11px] leading-tight ${value === l.tier ? "border-brand-400 bg-brand-50" : "border-neutral-200"}`}
                    onClick={() => set(l.tier)}
                  >
                    {l.label}
                    <span className="block font-semibold tabular-nums">{vnd(l.price)}</span>
                  </button>
                ))}
              </div>
            </div>
          ))}
          <div>
            <p className="text-xs font-medium">Địa điểm (vé mỗi người · thời gian)</p>
            <ul className="mt-1 divide-y divide-neutral-100">
              {[...o.sights]
                .sort((x, y) => y.price - x.price)
                .map((s) => (
                  <li key={s.id}>
                    <label className="flex cursor-pointer items-center gap-2 py-1.5 text-xs">
                      <input type="checkbox" className="h-4 w-4 accent-brand-600" checked={sights.includes(s.id)} onChange={() => toggleSight(s.id)} />
                      <span className="flex-1">
                        {s.name}
                        <span className="block text-[11px] text-neutral-500">
                          {hours(s.duration_min)}
                          {s.area && ` · ${s.area}`}
                        </span>
                      </span>
                      <span className="tabular-nums">{s.price > 0 ? vnd(s.price) : "Miễn phí"}</span>
                    </label>
                  </li>
                ))}
            </ul>
          </div>
          {calc && (
            <div className="rounded-lg bg-neutral-50 p-2 text-xs">
              <div className="flex justify-between">
                <span>Tổng ước tính (gồm dự phòng {o.buffer_pct}%)</span>
                <span className="font-semibold tabular-nums">{vnd(calc.total)}</span>
              </div>
              <p className={`mt-0.5 ${calc.over > 0 ? "text-amber-700" : "text-emerald-700"}`}>
                {calc.over > 0 ? `Vượt budget ${vnd(calc.over)}` : `Vừa budget ${vnd(effectiveTotal)} (còn ${vnd(-calc.over)})`}
              </p>
              {calc.over > 0 && (
                <div className="mt-2 grid grid-cols-2 gap-1">
                  <button className="btn-ghost text-[11px]" onClick={() => setRaised(Math.ceil(calc.total / 100_000) * 100_000)}>
                    Nâng budget lên {vnd(Math.ceil(calc.total / 100_000) * 100_000)}
                  </button>
                  <button className="btn-primary text-[11px]" onClick={fitBudget}>
                    Chọn lại cho vừa budget
                  </button>
                </div>
              )}
              {raised !== null && (
                <p className="mt-1 text-[11px] text-neutral-500">
                  Đã nâng budget lên {vnd(raised)} cả nhóm (khoảng {vnd(Math.ceil(raised / Math.max(going, 1)))}/người).{" "}
                  <button className="underline" onClick={() => setRaised(null)}>
                    Bỏ
                  </button>
                </p>
              )}
              <p className={`mt-0.5 ${calc.used > calc.cap ? "text-rose-700" : "text-neutral-500"}`}>
                Thời gian tham quan khoảng {hours(calc.used)} / tối đa {hours(calc.cap)}
                {calc.used > calc.cap && ": bỏ bớt vài điểm"}
              </p>
            </div>
          )}
        </>
      )}
      {ready && opts && !opts.available && <p className="text-xs text-neutral-500">Chưa có dữ liệu {destination}. Bấm để agent tra rồi lên kế hoạch.</p>}

      <button
        className="btn-primary w-full"
        disabled={a.busy || !ready || (calc !== null && calc.used > calc.cap)}
        onClick={submit}
      >
        Lên kế hoạch cho {going} người
      </button>
      <ActionNote message={a.message} />
    </div>
  );
}

/** Sức chứa tham quan từng ngày theo vé đã chọn, cùng công thức với server (`TripWindow`): ngày đầu từ giờ tới + 1 giờ
 * (sớm nhất 8:00), ngày cuối tới giờ về − 1 giờ (xe) / 2 giờ (máy bay), trừ nghỉ trưa, tối đa 6 giờ mỗi ngày. */
function windowCaps(out: Trip, back: Trip, days: number): number[] {
  const first = Math.ceil(Math.max(((out.depart_min + out.duration_min) % 1440) + 60, 480) / 15) * 15;
  const last = Math.max(0, back.depart_min - (back.kind === "flight" ? 120 : 60));
  const span = (a: number, b: number) => Math.min(360, Math.max(0, b - a - (a < 690 && b > 780 ? 90 : 0)));
  return Array.from({ length: days }, (_, i) => {
    const d = i + 1;
    if (days === 1) return span(first, last);
    if (d === 1) return span(first, 1050);
    if (d === days) return span(480, last);
    return 360;
  });
}
