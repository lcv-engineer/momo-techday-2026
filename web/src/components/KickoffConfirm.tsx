"use client";

import { useEffect, useMemo, useState } from "react";

import { Icon } from "@/components/Icon";
import { mapsUrl, SightThumb } from "@/components/SightMedia";
import {
  AgentReply,
  CardCtx,
  funds,
  Sandbox,
  Trip,
  TripOptions,
  vnd,
} from "@/lib/api";
import { ActionNote, useAction } from "@/lib/useAction";

type Confirm = Extract<AgentReply, { type: "kickoff_confirm" }>;
type Options = Extract<TripOptions, { available: true }>;

/** "Vừa budget" (BL §7.4, quyết định 01/12): dự toán không vượt budget quá 20%. */
const OVER_BUDGET = 1.2;
const MAX_SUGGESTIONS = 3;
const MONTHS = Array.from({ length: 12 }, (_, i) => i + 1);
const DAYS = Array.from({ length: 14 }, (_, i) => i + 1);

const hhmm = (m: number) =>
  `${String(Math.floor((m % 1440) / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
const hours = (min: number) =>
  min < 60
    ? `${min} phút`
    : `${(min / 60).toFixed(min % 60 ? 1 : 0).replace(".", ",")} giờ`;

/** Phần tầng 1 đã chốt, chuyển sang các bước chọn ở tab Kế hoạch. */
export type Picked = {
  destination: string;
  /** Nơi xuất phát (03/12): bắt buộc, câu nói hoặc chọn trên thẻ. */
  origin: string;
  days: number;
  months: number;
  /** Đi gần (03/12): đi sau mấy ngày; có thì bỏ qua `months`. */
  departDays: number | null;
  budget: number;
  scope: "per_person" | "total";
  picked: string[];
  going: number;
};

/**
 * Thẻ lên kèo trong chat (gộp 02/12): hỏi đúng phần câu chưa rõ (quyết định 01/12): ai đi, budget, budget cho ai, số
 * ngày, điểm đến (gợi ý điểm vừa budget), khi nào đi. Đủ thông tin thì hiện nút "Chọn chi tiết ›" mở các bước chọn ở
 * tab Kế hoạch (quyết định 02/12). Điểm đến chưa có dữ liệu thì bấm "Lên kế hoạch" để agent tra.
 */
export function KickoffConfirm({
  reply,
  sandbox,
  as,
  onCreated,
  onOpen,
  patch,
}: {
  reply: Confirm;
  sandbox: Sandbox;
  as: string;
  onCreated: (fundId: string) => void;
  /** Mở các bước chọn (vé → chỗ ở → ăn uống → địa điểm → xem lại) ở tab Kế hoạch. */
  onOpen: (p: Picked) => void;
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
  // Khi nào đi: "d:N" = sau N ngày (đi gần, 03/12), "m:N" = sau N tháng.
  const [when, setWhen] = useState(
    reply.form.depart_in_days
      ? `d:${reply.form.depart_in_days}`
      : reply.form.depart_in_months
        ? `m:${reply.form.depart_in_months}`
        : "",
  );
  const months = when.startsWith("m:")
    ? Number(when.slice(2))
    : when
      ? 0
      : null;
  const departDays = when.startsWith("d:") ? Number(when.slice(2)) : null;
  const [destination, setDestination] = useState(reply.form.destination);
  const [budgetText, setBudgetText] = useState("");
  const [agentBudget, setAgentBudget] = useState<{
    budget: number;
    scope: "per_person" | "total";
  } | null>(null);
  useEffect(() => {
    if (patch) setAgentBudget({ budget: patch.budget, scope: patch.scope });
  }, [patch]);
  const a = useAction();
  const [opts, setOpts] = useState<TripOptions | null>(null);

  // Đi từ đâu (03/12): câu không nói, hoặc nói nơi chưa có lịch chuyến → chọn trên thẻ.
  const [origin, setOrigin] = useState(reply.form.origin ?? "");
  const askDestination = reply.form.destination === "";
  const askBudget = reply.budget === null;
  const typed = Number(budgetText.replace(/\D/g, ""));
  const scope = agentBudget?.scope ?? scopeState;
  const budget =
    agentBudget?.budget ?? reply.budget ?? (typed > 0 ? typed : null);
  const going = reply.ask_people ? picked.length : reply.members.length;
  const perPerson =
    budget === null
      ? null
      : scope === "per_person"
        ? budget
        : scope === "total"
          ? budget / Math.max(going, 1)
          : null;
  const budgetTotal =
    budget === null ? 0 : scope === "total" ? budget : budget * going;
  const suggestions =
    perPerson === null || days === null
      ? []
      : reply.suggestions
          .flatMap((s) =>
            s.estimates
              .filter((e) => e.days === days)
              .map((e) => ({ destination: s.destination, est: e.per_person })),
          )
          .filter((o) => o.est <= perPerson * OVER_BUDGET)
          .sort(
            (x, y) => Math.abs(perPerson - x.est) - Math.abs(perPerson - y.est),
          )
          .slice(0, MAX_SUGGESTIONS);

  const ready =
    budget !== null &&
    scope !== null &&
    picked.length > 0 &&
    days !== null &&
    months !== null &&
    origin !== "" &&
    destination !== "" &&
    origin !== destination;

  // Đủ thông tin → xem điểm đến đã có dữ liệu chưa (có thì mở các bước chọn, chưa thì agent tra).
  useEffect(() => {
    if (!ready || days === null) return;
    let live = true;
    funds
      .tripOptions(sandbox, as, {
        destination,
        origin,
        days,
        people: going,
        budget_total: budgetTotal,
      })
      .then((o) => live && setOpts(o))
      .catch(() => live && setOpts(null));
    return () => {
      live = false;
    };
  }, [ready, sandbox, as, destination, origin, days, going, budgetTotal]);

  const toggle = (id: string) =>
    setPicked((p) =>
      id === as ? p : p.includes(id) ? p.filter((x) => x !== id) : [...p, id],
    );

  const open = () => {
    if (
      !ready ||
      budget === null ||
      scope === null ||
      days === null ||
      months === null
    )
      return;
    onOpen({
      destination,
      origin,
      days,
      months,
      departDays,
      budget,
      scope,
      picked,
      going,
    });
  };

  // Điểm đến chưa có dữ liệu: lên kèo không kèm lựa chọn, API trả "đang tra".
  const research = () =>
    a.run(async () => {
      const r = (await funds.kickoff(sandbox, as, {
        ...reply.form,
        origin,
        destination,
        days: days ?? 0,
        depart_in_months: months ?? 0,
        depart_in_days: departDays,
        split_mode: reply.form.split_mode ?? undefined,
        budget_per_person: scope === "per_person" ? (budget ?? 0) : undefined,
        budget_total: scope === "total" ? (budget ?? 0) : undefined,
        member_ids: reply.ask_people ? picked : [],
        transport: reply.form.transport ?? undefined,
      })) as { fund_id?: string; text?: string };
      if (!r.fund_id)
        throw new Error(
          r.text ?? "Chưa lên được kế hoạch, thử lại sau ít phút.",
        );
      onCreated(r.fund_id);
      return r;
    }, "Đã lên kế hoạch. Cả nhóm vote ở tab Kế hoạch nhé.");

  return (
    <div className="space-y-3 rounded-xl border border-neutral-200 bg-white p-3 text-sm">
      {/* Tầng 1: phần câu chưa rõ. */}
      {reply.ask_people && (
        <div>
          <p className="text-xs font-medium">Ai đi chuyến này?</p>
          {reply.members.map((m) => (
            <label key={m.id} className="flex items-center gap-2 text-xs">
              <input
                type="checkbox"
                checked={picked.includes(m.id)}
                disabled={m.id === as}
                onChange={() => toggle(m.id)}
              />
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
            <span className="text-xs text-neutral-500">
              Mình đọc là {vnd(reply.budget_hint)}, bạn gõ lại cho chắc nhé.
            </span>
          )}
        </label>
      )}
      {reply.budget_scope === null && (
        <div>
          <p className="text-xs font-medium">
            {budget === null ? "Budget là:" : `Budget ${vnd(budget)} là:`}
          </p>
          <div className="mt-1 flex gap-2">
            <button
              className={scope === "total" ? "btn-primary" : "btn-ghost"}
              onClick={() => setScope("total")}
            >
              Cho cả nhóm
            </button>
            <button
              className={scope === "per_person" ? "btn-primary" : "btn-ghost"}
              onClick={() => setScope("per_person")}
            >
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
              <button
                key={d}
                className={days === d ? "btn-primary" : "btn-ghost"}
                onClick={() => setDays(d)}
              >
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
            onChange={(e) =>
              setDays(e.target.value ? Number(e.target.value) : null)
            }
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
      {!reply.form.origin && (reply.origins?.length ?? 0) > 0 && (
        <div>
          <p className="text-xs font-medium">Bạn đi từ đâu?</p>
          {reply.origin_unknown && (
            <p className="text-[11px] text-amber-700">
              Chưa có lịch chuyến từ {reply.origin_unknown}, chọn nơi gần nhất
              nhé.
            </p>
          )}
          <div className="mt-1 flex flex-wrap gap-2">
            {reply.origins!.map((o) => (
              <button
                key={o}
                className={origin === o ? "btn-primary" : "btn-ghost"}
                onClick={() => setOrigin(o)}
              >
                {o}
              </button>
            ))}
          </div>
        </div>
      )}
      {origin !== "" && origin === destination && (
        <p className="text-xs text-amber-700">
          Điểm đến trùng nơi xuất phát, chọn điểm khác nhé.
        </p>
      )}
      {askDestination && (
        <div>
          <p className="text-xs font-medium">Điểm đến</p>
          {perPerson === null || days === null ? (
            <p className="text-xs text-neutral-500">
              Chọn budget, budget cho ai và số ngày để xem điểm vừa budget.
            </p>
          ) : suggestions.length === 0 ? (
            <p className="text-xs text-neutral-500">
              Chưa có điểm nào vừa {vnd(Math.round(perPerson))}/người.
            </p>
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
      {reply.form.depart_in_months === null && !reply.form.depart_in_days && (
        <label className="block">
          <span className="text-xs font-medium">Khi nào đi?</span>
          <select
            className="mt-1 w-full rounded border border-neutral-200 p-1"
            value={when}
            onChange={(e) => setWhen(e.target.value)}
          >
            <option value="">Chọn…</option>
            {/* Đi gần thì góp 1 lần rồi đi; đi xa thì góp theo tháng (quyết định 03/12). */}
            <optgroup label="Đi gần · góp 1 lần">
              {(reply.weekend_in_days ?? 0) >= 2 && (
                <option value={`d:${reply.weekend_in_days}`}>
                  Cuối tuần này ({reply.weekend_in_days} ngày nữa)
                </option>
              )}
              <option value="d:7">1 tuần nữa</option>
              <option value="d:14">2 tuần nữa</option>
            </optgroup>
            <optgroup label="Đi xa · góp theo tháng">
              {MONTHS.map((m) => (
                <option key={m} value={`m:${m}`}>
                  {m} tháng nữa
                </option>
              ))}
            </optgroup>
          </select>
        </label>
      )}
      {!ready && (
        <p className="text-[11px] text-neutral-500">
          Điền đủ phần trên để chọn vé, chỗ ở và địa điểm.
        </p>
      )}
      {ready && (
        <p className="flex items-center gap-1.5 border-t border-neutral-100 pt-2 font-semibold">
          <Icon name="pin" className="h-4 w-4 text-brand-600" />
          {destination} · {days} ngày · {going} người · budget{" "}
          {vnd(budgetTotal)}
        </p>
      )}
      {ready && opts && !opts.available ? (
        <>
          <p className="text-xs text-neutral-500">
            Chưa có dữ liệu {destination}. Bấm để agent tra rồi lên kế hoạch.
          </p>
          <button
            className="btn-primary w-full"
            disabled={a.busy}
            onClick={research}
          >
            Lên kế hoạch cho {going} người
          </button>
        </>
      ) : (
        <button
          className="btn-primary w-full"
          disabled={!ready || !opts}
          onClick={open}
        >
          Chọn chi tiết ›
        </button>
      )}
      <ActionNote message={a.message} />
    </div>
  );
}

const STEPS = ["Vé đi lại", "Chỗ ở", "Ăn uống", "Địa điểm", "Xem lại"] as const;

/**
 * Các bước chọn ở tab Kế hoạch (quyết định 02/12), như app đặt tour: 1 Vé đi lại (xe / tàu / máy bay, chuyến đi và về)
 * → 2 Chỗ ở → 3 Ăn uống → 4 Địa điểm (thấy giờ trống theo vé) → 5 Xem lại + Lên kế hoạch. Phần vừa budget chọn sẵn;
 * bước nào cũng hiện tạm tính và còn bao nhiêu so với budget. Bấm "Lên kế hoạch" → `POST /trips` với đúng lựa chọn.
 */
export function KickoffSteps({
  reply,
  base,
  sandbox,
  as,
  onCreated,
  onBack,
  onContext,
  patch,
}: {
  reply: Confirm;
  base: Picked;
  sandbox: Sandbox;
  as: string;
  onCreated: (fundId: string) => void;
  /** ‹ ở bước đầu: về chat. */
  onBack: () => void;
  /** Báo số liệu cho khung chat, để agent trả lời câu hỏi về budget bằng số thật (02/12). */
  onContext?: (c: CardCtx | null) => void;
  patch?: { budget: number; scope: "per_person" | "total"; n: number } | null;
}) {
  const going = base.going;
  const [agentBudget, setAgentBudget] = useState<{
    budget: number;
    scope: "per_person" | "total";
  } | null>(null);
  // "Nâng budget": giữ nguyên lựa chọn, budget cả nhóm bằng tổng hiện tại (làm tròn lên 100k).
  const [raised, setRaised] = useState<number | null>(null);
  useEffect(() => {
    if (!patch) return;
    setAgentBudget({ budget: patch.budget, scope: patch.scope });
    setRaised(null);
  }, [patch]);
  const scope = agentBudget?.scope ?? base.scope;
  const budget = agentBudget?.budget ?? base.budget;
  const budgetTotal = scope === "total" ? budget : budget * going;
  const effectiveTotal = raised ?? budgetTotal;
  const a = useAction();
  const [step, setStep] = useState(0);

  const [opts, setOpts] = useState<TripOptions | null>(null);
  const [transport, setTransport] = useState<"bus" | "flight" | "train" | null>(
    reply.form.transport ?? null,
  );
  const [stay, setStay] = useState(0);
  const [food, setFood] = useState(0);
  const [sights, setSights] = useState<string[]>([]);
  const [outTrip, setOutTrip] = useState<string | null>(null);
  const [backTrip, setBackTrip] = useState<string | null>(null);
  // Chiều về đi loại khác chiều đi (03/12: vd. bay đi, tàu về); null = cùng loại chiều đi.
  const [backKind, setBackKind] = useState<"bus" | "flight" | "train" | null>(
    null,
  );

  useEffect(() => {
    let live = true;
    funds
      .tripOptions(sandbox, as, {
        destination: base.destination,
        origin: base.origin,
        days: base.days,
        people: going,
        budget_total: budgetTotal,
      })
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
  }, [
    sandbox,
    as,
    base.destination,
    base.origin,
    base.days,
    going,
    budgetTotal,
  ]);

  const o = opts?.available ? (opts as Options) : null;
  const calc = useMemo(() => {
    if (!o) return null;
    const tr = o.transport.find((t) => t.kind === transport) ?? o.transport[0];
    const legs = [
      o.trips.out.find((t) => t.id === outTrip),
      o.trips.back.find((t) => t.id === backTrip),
    ];
    const legCost =
      legs[0] && legs[1] ? (legs[0].price + legs[1].price) * going : null;
    const st = o.stay.find((s) => s.tier === stay) ?? o.stay[0];
    const fd = o.food.find((f) => f.tier === food) ?? o.food[0];
    const chosen = o.sights.filter((s) => sights.includes(s.id));
    const parts = {
      transport: legCost ?? (tr?.price ?? 0) * going,
      stay: (st?.price ?? 0) * going * o.nights,
      food: (fd?.price ?? 0) * going * o.days,
      sights: chosen.reduce((s, x) => s + x.price * going, 0),
    };
    const sub = parts.transport + parts.stay + parts.food + parts.sights;
    const total = sub + Math.ceil((sub * o.buffer_pct) / 100);
    const used =
      chosen.reduce((s, x) => s + x.duration_min, 0) +
      o.travel_between_min * Math.max(0, chosen.length - o.days);
    const caps =
      legs[0] && legs[1]
        ? windowCaps(legs[0], legs[1], o.days)
        : o.capacity_min;
    const cap = caps.reduce((s, x) => s + x, 0);
    const unplaced = unplacedSights(chosen, caps);
    return {
      total,
      used,
      cap,
      unplaced,
      over: total - effectiveTotal,
      parts,
      legs,
      st,
      fd,
      chosen,
    };
  }, [
    o,
    transport,
    stay,
    food,
    sights,
    going,
    effectiveTotal,
    outTrip,
    backTrip,
  ]);

  useEffect(() => {
    onContext?.(
      o && calc
        ? {
            destination: o.destination,
            people: going,
            budget_total: effectiveTotal,
            total: calc.total,
            scope: raised !== null ? "total" : scope,
          }
        : null,
    );
  }, [o, calc, going, effectiveTotal, raised, scope, onContext]);

  const fitBudget = () => {
    if (!o) return;
    setRaised(null);
    setTransport(o.recommended.transport);
    setBackKind(null);
    setStay(o.recommended.stay_tier);
    setFood(o.recommended.food_tier);
    setSights(o.recommended.sight_ids);
    setOutTrip(o.recommended.out_trip_id);
    setBackTrip(o.recommended.back_trip_id);
  };
  const toggleSight = (id: string) =>
    setSights((s) => (s.includes(id) ? s.filter((x) => x !== id) : [...s, id]));
  // Đổi xe / tàu / máy bay: chọn sẵn chuyến rẻ nhất mỗi chiều của loại đó.
  const pickKind = (kind: "bus" | "flight" | "train") => {
    setTransport(kind);
    setBackKind(null);
    if (!o) return;
    setOutTrip(o.trips.out.find((t) => t.kind === kind)?.id ?? null);
    setBackTrip(o.trips.back.find((t) => t.kind === kind)?.id ?? null);
  };

  const submit = () =>
    a.run(async () => {
      const r = (await funds.kickoff(sandbox, as, {
        ...reply.form,
        origin: base.origin,
        destination: base.destination,
        days: base.days,
        depart_in_months: base.months,
        depart_in_days: base.departDays,
        split_mode: reply.form.split_mode ?? undefined,
        budget_per_person:
          raised === null && scope === "per_person" ? budget : undefined,
        budget_total:
          raised !== null ? raised : scope === "total" ? budget : undefined,
        member_ids: reply.ask_people ? base.picked : [],
        transport: transport ?? undefined,
        selection: {
          sight_ids: sights,
          stay_tier: stay,
          food_tier: food,
          out_trip_id: outTrip,
          back_trip_id: backTrip,
        },
      })) as { fund_id?: string; text?: string };
      if (!r.fund_id)
        throw new Error(
          r.text ?? "Chưa lên được kế hoạch, thử lại sau ít phút.",
        );
      onCreated(r.fund_id);
      return r;
    }, "Đã lên kế hoạch. Cả nhóm vote ở tab Kế hoạch nhé.");

  const tripRow = (t: Trip, on: boolean, pick: () => void) => (
    <button
      key={t.id}
      className={`mt-1 flex w-full items-center gap-2 rounded-lg border px-2 py-1.5 text-left text-xs ${on ? "border-brand-400 bg-brand-50" : "border-neutral-200"}`}
      onClick={pick}
    >
      {on ? (
        <Icon name="circle-check" className="h-4 w-4 shrink-0 text-brand-600" />
      ) : (
        <span className="h-4 w-4 shrink-0 rounded-full border-2 border-neutral-300" />
      )}
      <span className="w-[92px] shrink-0 font-semibold tabular-nums">
        {hhmm(t.depart_min)} → {hhmm(t.depart_min + t.duration_min)}
        {t.depart_min + t.duration_min >= 1440 && (
          <sup className="font-normal text-neutral-500">+1</sup>
        )}
      </span>
      <span className="min-w-0 flex-1 truncate">
        {t.name}
        <span className="block text-[11px] text-neutral-500">
          {hours(t.duration_min)}
        </span>
      </span>
      <span className="shrink-0 tabular-nums">{vnd(t.price)}</span>
    </button>
  );

  const levelList = (
    levels: Options["stay"],
    value: number,
    set: (t: number) => void,
    unit: string,
    times: number,
  ) => (
    <div className="space-y-2">
      {levels.map((l) => (
        <button
          key={l.tier}
          className={`flex w-full items-center gap-3 rounded-xl border p-3 text-left ${value === l.tier ? "border-brand-400 bg-brand-50" : "border-neutral-200"}`}
          onClick={() => set(l.tier)}
        >
          {value === l.tier ? (
            <Icon
              name="circle-check"
              className="h-5 w-5 shrink-0 text-brand-600"
            />
          ) : (
            <span className="h-5 w-5 shrink-0 rounded-full border-2 border-neutral-300" />
          )}
          <span className="flex-1">
            <span className="block text-sm font-medium first-letter:uppercase">
              {l.label}
            </span>
            <span className="block text-[11px] text-neutral-500">
              {vnd(l.price)}/{unit}
            </span>
          </span>
          <span className="text-sm font-semibold tabular-nums">
            {vnd(l.price * going * times)}
          </span>
        </button>
      ))}
      <p className="text-[11px] text-neutral-500">
        Số bên phải là cả nhóm {going} người.
      </p>
    </div>
  );

  const header = (
    <div className="flex items-center gap-2">
      <button
        className="rounded-full px-2 py-1 text-lg leading-none text-brand-700 hover:bg-brand-50"
        aria-label="Quay lại"
        onClick={() => (step === 0 ? onBack() : setStep(step - 1))}
      >
        ‹
      </button>
      <div className="min-w-0 flex-1">
        <p className="text-[11px] text-neutral-500">
          {base.destination} · {base.days} ngày · {going} người · Bước{" "}
          {step + 1}/{STEPS.length}
        </p>
        <p className="font-semibold">{STEPS[step]}</p>
      </div>
    </div>
  );

  if (!o || !calc) {
    return (
      <div className="space-y-3 text-sm">
        {header}
        <p className="text-xs text-neutral-500">
          {opts && !opts.available
            ? `Chưa có dữ liệu ${base.destination}.`
            : "Đang tải lựa chọn…"}
        </p>
      </div>
    );
  }

  const left = -calc.over;
  return (
    <div className="space-y-3 text-sm">
      {header}
      <div className="flex gap-1" aria-hidden>
        {STEPS.map((s, i) => (
          <span
            key={s}
            className={`h-1 flex-1 rounded-full ${i <= step ? "bg-brand-600" : "bg-neutral-200"}`}
          />
        ))}
      </div>
      <div
        className={`flex items-center justify-between rounded-xl px-3 py-2 text-xs ${calc.over > 0 ? "bg-amber-50 text-amber-800" : "bg-emerald-50 text-emerald-800"}`}
      >
        <span>
          Tạm tính{" "}
          <span className="font-semibold tabular-nums">{vnd(calc.total)}</span>
          <span className="opacity-70"> (gồm dự phòng {o.buffer_pct}%)</span>
        </span>
        <span className="font-medium">
          {calc.over > 0 ? `Vượt ${vnd(calc.over)}` : `Còn ${vnd(left)}`}
        </span>
      </div>

      {step === 0 && o.trips.out.length === 0 && (
        <p className="rounded-lg bg-amber-50 p-2 text-xs text-amber-800">
          Chưa có lịch chuyến từ {o.origin} đi {o.destination} (chưa có chuyến
          thẳng trong dữ liệu). Quay lại chat chọn nơi xuất phát khác nhé.
        </p>
      )}
      {step === 0 && (
        <div>
          <p className="text-[11px] text-neutral-500">
            Từ {o.origin}, giá một chiều mỗi người (giá giả lập có căn cứ).
          </p>
          <div
            className={`mt-1 grid gap-1 ${o.transport.length > 2 ? "grid-cols-3" : "grid-cols-2"}`}
          >
            {o.transport.map((t) => (
              <button
                key={t.kind}
                className={`rounded-lg border px-2 py-1.5 text-xs ${transport === t.kind ? "border-brand-400 bg-brand-50 font-semibold" : "border-neutral-200"}`}
                onClick={() => pickKind(t.kind)}
              >
                {t.kind === "bus"
                  ? "Xe"
                  : t.kind === "train"
                    ? "Tàu"
                    : "Máy bay"}
                {t.travel_min && (
                  <span className="font-normal text-neutral-500">
                    {" "}
                    · {hours(t.travel_min)}
                  </span>
                )}
                {o.recommended.transport === t.kind && (
                  <span className="ml-1 rounded-full bg-emerald-100 px-1.5 text-[10px] font-normal text-emerald-800">
                    gợi ý
                  </span>
                )}
              </button>
            ))}
          </div>
          {[
            [
              "Chiều đi · ngày đầu",
              o.trips.out,
              outTrip,
              setOutTrip,
              transport,
              null,
            ] as const,
            [
              "Chiều về · ngày cuối",
              o.trips.back,
              backTrip,
              setBackTrip,
              backKind ?? transport,
              (k: "bus" | "flight" | "train") => {
                setBackKind(k === transport ? null : k);
                setBackTrip(o.trips.back.find((t) => t.kind === k)?.id ?? null);
              },
            ] as const,
          ].map(([title, list, value, set, kind, switchKind]) => {
            const rows = list.filter((t) => t.kind === kind);
            const kinds = [...new Set(list.map((t) => t.kind))];
            return rows.length > 0 ? (
              <div key={title} className="mt-2">
                <div className="flex items-center justify-between gap-2">
                  <p className="text-[11px] font-medium uppercase tracking-wide text-neutral-400">
                    {title}
                  </p>
                  {switchKind && kinds.length > 1 && (
                    <div className="flex gap-1">
                      {kinds.map((k) => (
                        <button
                          key={k}
                          className={`rounded-full border px-2 py-0.5 text-[10px] ${k === kind ? "border-brand-400 bg-brand-50 font-semibold text-brand-700" : "border-neutral-200 text-neutral-600"}`}
                          onClick={() => switchKind(k)}
                        >
                          {k === "bus"
                            ? "Xe"
                            : k === "train"
                              ? "Tàu"
                              : "Máy bay"}
                        </button>
                      ))}
                    </div>
                  )}
                </div>
                {rows.map((t) => tripRow(t, value === t.id, () => set(t.id)))}
              </div>
            ) : null;
          })}
          <p className="mt-1 text-[11px] text-neutral-500">
            Khi quỹ đủ tiền agent chuẩn bị đặt đúng chuyến này, chủ quỹ bấm xác
            nhận.
          </p>
        </div>
      )}
      {step === 1 &&
        levelList(
          o.stay,
          stay,
          setStay,
          `người/đêm · ${o.nights} đêm`,
          o.nights,
        )}
      {step === 2 &&
        levelList(o.food, food, setFood, `người/ngày · ${o.days} ngày`, o.days)}
      {step === 3 && (
        <div>
          <p className="text-xs text-neutral-500">
            Thời gian tham quan {hours(calc.used)} / tối đa {hours(calc.cap)}{" "}
            theo giờ vé
          </p>
          {calc.unplaced.length > 0 && (
            <p className="mt-1 rounded-lg bg-rose-50 p-2 text-[11px] text-rose-700">
              Không xếp vừa lịch theo giờ vé: {calc.unplaced.join(", ")}. Bỏ bớt
              điểm, hoặc về bước Vé chọn chuyến tới sớm / về muộn hơn.
            </p>
          )}
          <ul className="mt-1 divide-y divide-neutral-100">
            {[...o.sights]
              .sort((x, y) => y.price - x.price)
              .map((s) => (
                <li key={s.id}>
                  <label className="flex cursor-pointer items-center gap-2 py-2 text-xs">
                    <input
                      type="checkbox"
                      className="h-4 w-4 accent-brand-600"
                      checked={sights.includes(s.id)}
                      onChange={() => toggleSight(s.id)}
                    />
                    <SightThumb media={s.media} name={s.name} />
                    <span className="min-w-0 flex-1">
                      {s.name}
                      <span className="block text-[11px] text-neutral-500">
                        {hours(s.duration_min)}
                        {s.area && ` · ${s.area}`}
                      </span>
                      <a
                        href={mapsUrl(s.name, o.destination)}
                        target="_blank"
                        rel="noreferrer"
                        className="text-[11px] font-medium text-brand-700"
                        onClick={(e) => e.stopPropagation()}
                      >
                        Xem review ›
                      </a>
                    </span>
                    <span className="tabular-nums">
                      {s.price > 0 ? vnd(s.price) : "Miễn phí"}
                    </span>
                  </label>
                </li>
              ))}
          </ul>
        </div>
      )}
      {step === 4 && (
        <div className="space-y-2">
          <div className="overflow-hidden rounded-xl ring-1 ring-neutral-200">
            {(
              [
                [
                  0,
                  "Vé đi lại",
                  calc.legs[0] && calc.legs[1]
                    ? `Đi ${hhmm(calc.legs[0].depart_min)} · Về ${hhmm(calc.legs[1].depart_min)} · ${calc.legs[0].name}`
                    : "",
                  calc.parts.transport,
                ],
                [
                  1,
                  "Chỗ ở",
                  `${calc.st?.label ?? ""} · ${o.nights} đêm`,
                  calc.parts.stay,
                ],
                [
                  2,
                  "Ăn uống",
                  `${calc.fd?.label ?? ""} · ${o.days} ngày`,
                  calc.parts.food,
                ],
                [
                  3,
                  "Địa điểm",
                  `${calc.chosen.length} điểm · ${hours(calc.used)}`,
                  calc.parts.sights,
                ],
              ] as const
            ).map(([i, title, sub, amount]) => (
              <button
                key={title}
                className="flex w-full items-center gap-2 border-t border-neutral-100 px-3 py-2 text-left first:border-t-0 hover:bg-neutral-50"
                onClick={() => setStep(i)}
              >
                <span className="min-w-0 flex-1">
                  <span className="block text-xs font-medium">{title}</span>
                  <span className="block truncate text-[11px] text-neutral-500">
                    {sub}
                  </span>
                </span>
                <span className="text-xs font-semibold tabular-nums">
                  {vnd(amount)}
                </span>
                <span className="text-neutral-400">›</span>
              </button>
            ))}
          </div>
          <div className="rounded-lg bg-neutral-50 p-2 text-xs">
            <div className="flex justify-between">
              <span>Tổng ước tính (gồm dự phòng {o.buffer_pct}%)</span>
              <span className="font-semibold tabular-nums">
                {vnd(calc.total)}
              </span>
            </div>
            <p
              className={`mt-0.5 ${calc.over > 0 ? "text-amber-700" : "text-emerald-700"}`}
            >
              {calc.over > 0
                ? `Vượt budget ${vnd(calc.over)}`
                : `Vừa budget ${vnd(effectiveTotal)} (còn ${vnd(left)})`}
            </p>
            {calc.over > 0 && (
              <div className="mt-2 grid grid-cols-2 gap-1">
                <button
                  className="btn-ghost text-[11px]"
                  onClick={() =>
                    setRaised(Math.ceil(calc.total / 100_000) * 100_000)
                  }
                >
                  Nâng budget lên{" "}
                  {vnd(Math.ceil(calc.total / 100_000) * 100_000)}
                </button>
                <button className="btn-primary text-[11px]" onClick={fitBudget}>
                  Chọn lại cho vừa budget
                </button>
              </div>
            )}
            {raised !== null && (
              <p className="mt-1 text-[11px] text-neutral-500">
                Đã nâng budget lên {vnd(raised)} cả nhóm (khoảng{" "}
                {vnd(Math.ceil(raised / Math.max(going, 1)))}/người).{" "}
                <button className="underline" onClick={() => setRaised(null)}>
                  Bỏ
                </button>
              </p>
            )}
          </div>
          {calc.unplaced.length > 0 && (
            <button
              className="w-full rounded-lg bg-rose-50 p-2 text-left text-[11px] text-rose-700"
              onClick={() => setStep(3)}
            >
              {calc.unplaced.length} điểm không xếp vừa lịch: bấm để bỏ bớt ›
            </button>
          )}
          <button
            className="btn-primary w-full"
            disabled={a.busy || calc.unplaced.length > 0}
            onClick={submit}
          >
            Lên kế hoạch cho {going} người
          </button>
        </div>
      )}
      {step < 4 && (
        <button
          className="btn-primary w-full"
          disabled={
            (step === 0 && (!outTrip || !backTrip)) ||
            (step === 3 && calc.unplaced.length > 0)
          }
          onClick={() => setStep(step + 1)}
        >
          Tiếp: {STEPS[step + 1]} ›
        </button>
      )}
      <ActionNote message={a.message} />
    </div>
  );
}

/** Điểm không xếp vừa lịch, cùng cách xếp với server (`by_area` + `fallback_with`): gom theo khu vực, điểm đắt trước;
 * mỗi ngày lấy lần lượt điểm còn vừa sức chứa ngày đó, giữa hai điểm 30 phút đi lại. */
function unplacedSights(
  chosen: {
    name: string;
    area: string | null;
    price: number;
    duration_min: number;
  }[],
  caps: number[],
): string[] {
  const area = (x: { area: string | null }) => x.area ?? "";
  let left = [...chosen].sort((x, y) =>
    area(x) < area(y) ? -1 : area(x) > area(y) ? 1 : y.price - x.price,
  );
  for (const cap of caps) {
    let used = 0;
    let n = 0;
    left = left.filter((s) => {
      const need = s.duration_min + (n ? 30 : 0);
      if (used + need > cap) return true;
      used += need;
      n += 1;
      return false;
    });
  }
  return left.map((s) => s.name);
}

/** Sức chứa tham quan từng ngày theo vé đã chọn, cùng công thức với server (`TripWindow`): ngày đầu từ giờ tới + 1 giờ
 * (sớm nhất 8:00), ngày cuối tới giờ về − 1 giờ (xe) / 2 giờ (máy bay), trừ nghỉ trưa, tối đa 6 giờ mỗi ngày. */
function windowCaps(out: Trip, back: Trip, days: number): number[] {
  const first =
    Math.ceil(
      Math.max(((out.depart_min + out.duration_min) % 1440) + 60, 480) / 15,
    ) * 15;
  const last = Math.max(
    0,
    back.depart_min - (back.kind === "flight" ? 120 : 60),
  );
  const span = (a: number, b: number) =>
    Math.min(360, Math.max(0, b - a - (a < 690 && b > 780 ? 90 : 0)));
  return Array.from({ length: days }, (_, i) => {
    const d = i + 1;
    if (days === 1) return span(first, last);
    if (d === 1) return span(first, 1050);
    if (d === days) return span(480, last);
    return 360;
  });
}
