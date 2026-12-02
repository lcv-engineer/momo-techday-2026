"use client";

import { useEffect, useMemo, useState } from "react";

import { Icon } from "@/components/Icon";
import { AgentReply, funds, Sandbox, Trip, TripOptions, vnd } from "@/lib/api";
import { ActionNote, useAction } from "@/lib/useAction";

type Confirm = Extract<AgentReply, { type: "kickoff_confirm" }>;
type Options = Extract<TripOptions, { available: true }>;

const hhmm = (m: number) => `${String(Math.floor((m % 1440) / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
const hours = (min: number) => (min < 60 ? `${min} phút` : `${(min / 60).toFixed(min % 60 ? 1 : 0).replace(".", ",")} giờ`);

/**
 * Thẻ đề xuất khi lên kèo bằng chat (quyết định 02/12): hỏi thêm nếu cần (ai đi, budget cho ai), rồi đưa địa điểm kèm
 * giá vé và thời gian, phương tiện kèm giá, hạng chỗ ở và ăn uống. Phần vừa budget được tick sẵn; người lên kèo chỉnh,
 * thấy tổng ngay, bấm "Lên kế hoạch" → `POST /trips` với đúng lựa chọn, nhóm biểu quyết như cũ.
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
  // Câu nói số người khác nhóm ("cho 4 người"): tick sẵn đúng số đó, gồm người lên kèo; người dùng đổi được.
  const [picked, setPicked] = useState<string[]>(() => {
    const all = reply.members.map((m) => m.id);
    if (!reply.ask_people || !reply.people_said) return all;
    return [as, ...all.filter((id) => id !== as)].slice(0, reply.people_said);
  });
  const [scope, setScope] = useState(reply.budget_scope);
  const [opts, setOpts] = useState<TripOptions | null>(null);
  const [transport, setTransport] = useState<"bus" | "flight" | null>(reply.form.transport ?? null);
  const [stay, setStay] = useState(0);
  const [food, setFood] = useState(0);
  const [sights, setSights] = useState<string[]>([]);
  const [outTrip, setOutTrip] = useState<string | null>(null);
  const [backTrip, setBackTrip] = useState<string | null>(null);
  const a = useAction();

  const people = reply.ask_people ? picked.length : reply.members.length;
  const budgetTotal = scope === "total" ? reply.budget : reply.budget * people;

  // Tải lựa chọn và phần tick sẵn mỗi khi số người hoặc budget đổi.
  useEffect(() => {
    if (scope === null || people === 0) return;
    let live = true;
    funds
      .tripOptions(sandbox, as, { destination: reply.form.destination, origin: reply.form.origin, days: reply.form.days, people, budget_total: budgetTotal })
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
  }, [sandbox, as, reply.form.destination, reply.form.origin, reply.form.days, people, budgetTotal, scope]);

  const o = opts?.available ? (opts as Options) : null;
  const calc = useMemo(() => {
    if (!o) return null;
    const tr = o.transport.find((t) => t.kind === transport) ?? o.transport[0];
    const legs = [o.trips.out.find((t) => t.id === outTrip), o.trips.back.find((t) => t.id === backTrip)];
    const legCost = legs[0] && legs[1] ? (legs[0].price + legs[1].price) * people : null;
    const st = o.stay.find((s) => s.tier === stay) ?? o.stay[0];
    const fd = o.food.find((f) => f.tier === food) ?? o.food[0];
    const chosen = o.sights.filter((s) => sights.includes(s.id));
    const sub =
      (legCost ?? (tr?.price ?? 0) * people) +
      (st?.price ?? 0) * people * o.nights +
      (fd?.price ?? 0) * people * o.days +
      chosen.reduce((s, x) => s + x.price * people, 0);
    const total = sub + Math.ceil((sub * o.buffer_pct) / 100);
    const used = chosen.reduce((s, x) => s + x.duration_min, 0) + o.travel_between_min * Math.max(0, chosen.length - o.days);
    const cap = (legs[0] && legs[1] ? windowCaps(legs[0], legs[1], o.days) : o.capacity_min).reduce((s, x) => s + x, 0);
    return { total, used, cap, over: total - budgetTotal };
  }, [o, transport, stay, food, sights, people, budgetTotal, outTrip, backTrip]);

  // Đổi xe / máy bay: chọn sẵn chuyến rẻ nhất mỗi chiều của loại đó.
  const pickKind = (kind: "bus" | "flight") => {
    setTransport(kind);
    if (!o) return;
    setOutTrip(o.trips.out.find((t) => t.kind === kind)?.id ?? null);
    setBackTrip(o.trips.back.find((t) => t.kind === kind)?.id ?? null);
  };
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

  const toggle = (id: string) =>
    setPicked((p) => (id === as ? p : p.includes(id) ? p.filter((x) => x !== id) : [...p, id]));
  const toggleSight = (id: string) => setSights((s) => (s.includes(id) ? s.filter((x) => x !== id) : [...s, id]));

  const submit = () =>
    a.run(async () => {
      const r = (await funds.kickoff(sandbox, as, {
        ...reply.form,
        split_mode: reply.form.split_mode ?? undefined,
        budget_per_person: scope === "per_person" ? reply.budget : undefined,
        budget_total: scope === "total" ? reply.budget : undefined,
        member_ids: reply.ask_people ? picked : [],
        transport: transport ?? undefined,
        selection: o ? { sight_ids: sights, stay_tier: stay, food_tier: food, out_trip_id: outTrip, back_trip_id: backTrip } : undefined,
      })) as { fund_id?: string; text?: string };
      // Điểm đến chưa có dữ liệu: API trả "đang tra" thay vì kế hoạch.
      if (!r.fund_id) throw new Error(r.text ?? "Chưa lên được kế hoạch, thử lại sau ít phút.");
      onCreated(r.fund_id);
      return r;
    }, "Đã lên kế hoạch. Cả nhóm vote ở tab Kế hoạch nhé.");

  return (
    <div className="space-y-3 rounded-xl border border-neutral-200 bg-white p-3 text-sm">
      <p className="flex items-center gap-1.5 font-semibold">
        <Icon name="pin" className="h-4 w-4 text-brand-600" />
        {reply.form.destination} · {reply.form.days} ngày · {people} người
      </p>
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
      {reply.budget_scope === null && (
        <div>
          <p className="text-xs font-medium">Budget {vnd(reply.budget)} là:</p>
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

      {o && (
        <>
          <div>
            <p className="text-xs font-medium">Phương tiện (từ {o.origin}, giá một chiều mỗi người · giá giả lập)</p>
            <div className="mt-1 grid grid-cols-2 gap-1">
              {o.transport.map((t) => (
                <button
                  key={t.kind}
                  className={`rounded-lg border px-2 py-1.5 text-xs ${transport === t.kind ? "border-brand-400 bg-brand-50 font-semibold" : "border-neutral-200"}`}
                  onClick={() => pickKind(t.kind)}
                >
                  {t.kind === "bus" ? "Xe" : "Máy bay"}
                  {t.travel_min && <span className="font-normal text-neutral-500"> · {hours(t.travel_min)}</span>}
                  {o.recommended.transport === t.kind && <span className="ml-1 rounded-full bg-emerald-100 px-1.5 text-[10px] font-normal text-emerald-800">gợi ý</span>}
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
                {calc.over > 0 ? `Vượt budget ${vnd(calc.over)}` : `Vừa budget ${vnd(budgetTotal)} (còn ${vnd(-calc.over)})`}
              </p>
              <p className={`mt-0.5 ${calc.used > calc.cap ? "text-rose-700" : "text-neutral-500"}`}>
                Thời gian tham quan khoảng {hours(calc.used)} / tối đa {hours(calc.cap)}
                {calc.used > calc.cap && ": bỏ bớt vài điểm"}
              </p>
            </div>
          )}
        </>
      )}
      {opts && !opts.available && <p className="text-xs text-neutral-500">Chưa có dữ liệu {reply.form.destination}. Bấm để agent tra rồi lên kế hoạch.</p>}

      <button
        className="btn-primary w-full"
        disabled={a.busy || scope === null || picked.length === 0 || (calc !== null && calc.used > calc.cap)}
        onClick={submit}
      >
        Lên kế hoạch cho {people} người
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
