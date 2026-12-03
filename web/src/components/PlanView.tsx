"use client";

import { useState } from "react";

import { BookingList } from "@/components/BookingList";
import { optionParts } from "@/components/FeedCard";
import { MyTickets } from "@/components/MyTickets";
import { Icon } from "@/components/Icon";
import { SightChange } from "@/components/SightChange";
import { SwipeRow } from "@/components/SwipeRow";
import { SightCard } from "@/components/SightMedia";
import { TripMap } from "@/components/TripMap";
import {
  AgentReply,
  dateVn,
  Fund,
  funds,
  PlanDay,
  Sandbox,
  TripPlan,
  vnd,
} from "@/lib/api";
import { ActionNote, useAction } from "@/lib/useAction";

/** "45 phút", "1 giờ", "1,5 giờ". */
function duration(min: number): string {
  if (min < 60) return `${min} phút`;
  const h = min / 60;
  return `${Number.isInteger(h) ? h : h.toFixed(1).replace(".", ",")} giờ`;
}

const voteLabel: Record<string, string> = {
  open: "đang mở",
  passed: "đã thông qua",
  rejected: "không thông qua",
  owner_decides: "hòa, chủ quỹ quyết",
};

export const phaseLabel: Record<string, string> = {
  kickoff: "lên kèo",
  planning: "kế hoạch",
  collecting: "tích lũy",
  pre_trip: "trước chuyến",
  traveling: "đang đi",
  settling: "tất toán",
  closed: "đã đóng",
};

/** Pha kế tiếp chủ quỹ chuyển tay được (POST /trips/:id/phase), kèm chữ trên nút. */
export const nextPhase: Record<string, [string, string]> = {
  collecting: ["pre_trip", "Chốt tiền, chuẩn bị đi"],
  pre_trip: ["traveling", "Bắt đầu chuyến đi"],
  traveling: ["settling", "Kết thúc chuyến đi"],
};

/** Màn con của tab Kế hoạch (quyết định 02/12): tổng quan ngắn, bấm từng mục để mở màn riêng như app thật. */
type Screen =
  "home" | "mine" | "itinerary" | "tickets" | "budget" | "booking" | "pact";

const screenTitle: Record<Exclude<Screen, "home">, string> = {
  mine: "Vé của tôi",
  itinerary: "Lịch trình",
  tickets: "Vé đi lại",
  budget: "Dự toán",
  booking: "Cần đặt",
  pact: "Giao kèo",
};

/** Màn Kế hoạch + Du lịch (TS §8): tổng quan (số tiền, các phiếu đang chờ) và các mục bấm vào để xem chi tiết. */
export function PlanView({
  plan,
  fund,
  sandbox,
  as,
}: {
  plan: TripPlan;
  fund: Fund | null;
  sandbox: Sandbox;
  as: string;
}) {
  const { run: act, message } = useAction();
  const [screen, setScreen] = useState<Screen>("home");

  const vote = plan.vote;
  const yesPct = vote
    ? Math.round((vote.yes / Math.max(plan.people, 1)) * 100)
    : 0;

  if (screen !== "home") {
    return (
      <div className="space-y-3 text-sm">
        <div className="flex items-center gap-2">
          <button
            className="rounded-full px-2 py-1 text-lg leading-none text-brand-700 hover:bg-brand-50"
            aria-label="Quay lại"
            onClick={() => setScreen("home")}
          >
            ‹
          </button>
          <p className="font-semibold">{screenTitle[screen]}</p>
        </div>
        {screen === "itinerary" && (
          <Itinerary plan={plan} sandbox={sandbox} as={as} />
        )}
        {screen === "mine" && (
          <MyTickets sandbox={sandbox} as={as} fundId={plan.fund_id} />
        )}
        {screen === "tickets" && <Tickets plan={plan} />}
        {screen === "budget" && <Budget plan={plan} />}
        {screen === "booking" && fund && (
          <BookingList plan={plan} fund={fund} sandbox={sandbox} as={as} />
        )}
        {screen === "pact" && (
          <Pact plan={plan} fund={fund} sandbox={sandbox} as={as} />
        )}
      </div>
    );
  }

  const stops = (plan.plan_days ?? []).reduce(
    (n, d) => n + (d.stops?.length ?? 0),
    0,
  );
  const toBook = plan.items.filter(
    (i) => i.bookable && i.status !== "purchased" && i.status !== "cancelled",
  ).length;
  const out = plan.tickets?.find((t) => t.direction === "out");
  const back = plan.tickets?.find((t) => t.direction === "back");
  const bought = plan.items.filter((i) => i.status === "purchased").length;
  const rows: [Exclude<Screen, "home">, string, string, boolean][] = [
    // Vé điện tử của tôi (03/12): có khi quỹ đã mua ít nhất một món.
    ["mine", "ticket", `${bought} món đã mua · vé riêng của bạn`, bought > 0],
    [
      "itinerary",
      "calendar",
      `${plan.days} ngày${stops ? ` · ${stops} điểm tham quan` : ""}`,
      !!plan.plan_days,
    ],
    [
      "tickets",
      out?.kind === "flight" ? "plane" : "ticket",
      out && back
        ? `Đi ${clock(out.depart_min)} · Về ${clock(back.depart_min)}`
        : "",
      (plan.tickets?.length ?? 0) > 0,
    ],
    ["budget", "receipt", `${vnd(plan.total)} (ước tính)`, true],
    [
      "booking",
      "wallet",
      toBook ? `${toBook} mục chưa đặt` : "Đã đặt hết",
      !!fund,
    ],
    [
      "pact",
      "shield",
      `${plan.pact_accepted}/${plan.people} người đã vào kèo`,
      !!plan.pact,
    ],
  ];

  return (
    <div className="space-y-4 text-sm">
      {/* Thẻ tóm tắt: những con số nhóm cần biết trước khi biểu quyết. */}
      <section className="rounded-2xl bg-brand-700 p-4 text-white shadow-sm">
        <div className="flex items-start justify-between gap-2">
          <div>
            <p className="flex items-center gap-1.5 text-lg font-semibold">
              <Icon name="pin" className="h-5 w-5" />
              {plan.destination}
            </p>
            <p className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs opacity-90">
              <span className="flex items-center gap-1">
                <Icon name="clock" className="h-3.5 w-3.5" />
                {plan.days} ngày
              </span>
              <span className="flex items-center gap-1">
                <Icon name="users" className="h-3.5 w-3.5" />
                {plan.people} người
              </span>
              {plan.depart_sim && (
                <span className="flex items-center gap-1">
                  <Icon name="calendar" className="h-3.5 w-3.5" />
                  {dateVn(plan.depart_sim)}
                </span>
              )}
              {plan.origin && (
                <span className="flex items-center gap-1">
                  <Icon name="arrow" className="h-3.5 w-3.5" />
                  từ {plan.origin}
                </span>
              )}
            </p>
          </div>
          <span className="shrink-0 whitespace-nowrap rounded-full bg-white/20 px-2 py-0.5 text-[11px]">
            {phaseLabel[plan.phase] ?? plan.phase}
          </span>
        </div>
        <div className="mt-3 grid grid-cols-2 gap-2">
          <div className="rounded-xl bg-white/10 p-2">
            <p className="flex items-center gap-1 text-[11px] opacity-80">
              <Icon name="receipt" className="h-3.5 w-3.5" />
              Dự toán (ước tính)
            </p>
            <p className="text-base font-semibold">{vnd(plan.total)}</p>
          </div>
          <div className="rounded-xl bg-white/10 p-2">
            <p className="flex items-center gap-1 text-[11px] opacity-80">
              <Icon name="wallet" className="h-3.5 w-3.5" />
              Mỗi người góp
            </p>
            <p className="text-base font-semibold">
              {!plan.monthly_amount
                ? "–"
                : plan.pay_months === 1
                  ? `${vnd(plan.monthly_amount)} · 1 lần`
                  : `${vnd(plan.monthly_amount)}/tháng`}
            </p>
          </div>
        </div>
        {vote && (
          <div className="mt-3 rounded-xl bg-white p-3 text-neutral-900">
            <div className="flex items-center justify-between gap-2 text-xs">
              <span className="flex min-w-0 items-center gap-1 font-medium">
                <Icon
                  name={
                    vote.status === "open"
                      ? "clock"
                      : vote.status === "rejected"
                        ? "circle-x"
                        : "circle-check"
                  }
                  className="h-4 w-4 shrink-0 text-brand-600"
                />
                <span className="truncate">
                  Biểu quyết: {voteLabel[vote.status] ?? vote.status}
                </span>
              </span>
              <span className="shrink-0 whitespace-nowrap text-neutral-500">
                {vote.yes}/{plan.people} đồng ý
                {vote.no > 0 && ` · ${vote.no} không`}
              </span>
            </div>
            <div className="mt-2 h-2 overflow-hidden rounded-full bg-neutral-200">
              <div
                className="h-full bg-emerald-500 transition-all"
                style={{ width: `${yesPct}%` }}
              />
            </div>
            {vote.status === "open" &&
              (vote.my_choice ? (
                <p className="mt-2 flex items-center gap-1 text-xs text-neutral-600">
                  <Icon
                    name="circle-check"
                    className="h-4 w-4 text-emerald-600"
                  />
                  Bạn đã bầu:{" "}
                  <span className="font-medium">
                    {vote.my_choice === "yes" ? "Đồng ý" : "Không"}
                  </span>
                </p>
              ) : (
                <div className="mt-2 grid grid-cols-2 gap-2">
                  <button
                    className="btn-primary"
                    onClick={() =>
                      act(
                        () => funds.ballot(sandbox, as, vote.vote_id, "yes"),
                        "Đã bầu Đồng ý",
                      )
                    }
                  >
                    Đồng ý
                  </button>
                  <button
                    className="btn-ghost"
                    onClick={() =>
                      act(
                        () => funds.ballot(sandbox, as, vote.vote_id, "no"),
                        "Đã bầu Không",
                      )
                    }
                  >
                    Không
                  </button>
                </div>
              ))}
          </div>
        )}
      </section>

      {plan.changes?.length > 0 && (
        <PlanChanges plan={plan} sandbox={sandbox} as={as} />
      )}
      {plan.package_vote && (
        <PackageVote plan={plan} sandbox={sandbox} as={as} />
      )}
      {plan.buffer_vote && (
        <BufferVote plan={plan} fund={fund} sandbox={sandbox} as={as} />
      )}
      {plan.can_edit && (
        <p className="flex items-start gap-1.5 rounded-xl bg-sky-50 p-2 text-[11px] text-sky-900">
          <Icon name="chat" className="mt-0.5 h-3.5 w-3.5 shrink-0" />
          Muốn đổi gì (vé xe, điểm chơi, chỗ ở…) thì nhắn agent ở tab Chat, vd
          “đổi vé xe giường nằm”. Agent hỏi lại rồi mở phiếu cho cả nhóm.
        </p>
      )}

      <nav className="overflow-hidden rounded-2xl bg-white shadow-sm ring-1 ring-neutral-100">
        {rows
          .filter((r) => r[3])
          .map(([key, icon, sub]) => (
            <button
              key={key}
              className="flex w-full items-center gap-3 border-t border-neutral-100 px-3 py-3 text-left first:border-t-0 hover:bg-neutral-50"
              onClick={() => setScreen(key)}
            >
              <Icon name={icon} className="h-5 w-5 shrink-0 text-brand-600" />
              <span className="min-w-0 flex-1">
                <span className="block font-medium">{screenTitle[key]}</span>
                {sub && (
                  <span className="block truncate text-[11px] text-neutral-500">
                    {sub}
                  </span>
                )}
              </span>
              <span className="text-lg leading-none text-neutral-400">›</span>
            </button>
          ))}
      </nav>

      <TripMap
        origin={plan.origin}
        destination={plan.destination}
        collected={fund?.collected ?? 0}
        total={plan.total}
        waiting={fund?.waiting ?? false}
      />
      <ActionNote message={message} />
    </div>
  );
}

/** Phiếu đổi kế hoạch đang mở (quyết định 02/12): ai cũng đề xuất qua chat, cả nhóm bầu ngay ở đây. */
function PlanChanges({
  plan,
  sandbox,
  as,
}: {
  plan: TripPlan;
  sandbox: Sandbox;
  as: string;
}) {
  const { run: act, message, busy } = useAction();
  return (
    <section className="space-y-2">
      {plan.changes.map((c) => (
        <div
          key={c.vote_id}
          className="rounded-2xl bg-white p-3 shadow-sm ring-1 ring-amber-200"
        >
          <div className="flex items-center justify-between gap-2">
            <p className="flex items-center gap-1.5 font-semibold">
              <Icon name="sliders" className="h-4 w-4 text-amber-600" />
              {c.by} đề xuất đổi kế hoạch
            </p>
            <span className="shrink-0 text-[11px] text-neutral-500">
              {c.yes}/{plan.people} đồng ý{c.no > 0 && ` · ${c.no} không`}
            </span>
          </div>
          <p className="mt-1 text-xs text-neutral-700">{c.summary}</p>
          {c.my_choice ? (
            <p className="mt-2 text-xs text-neutral-600">
              Bạn đã bầu:{" "}
              <span className="font-medium">
                {c.my_choice === "yes" ? "Đồng ý" : "Không"}
              </span>
            </p>
          ) : (
            <div className="mt-2 grid grid-cols-2 gap-2">
              <button
                className="btn-primary"
                disabled={busy}
                onClick={() =>
                  act(
                    () => funds.ballot(sandbox, as, c.vote_id, "yes"),
                    "Đã bầu Đồng ý",
                  )
                }
              >
                Đồng ý
              </button>
              <button
                className="btn-ghost"
                disabled={busy}
                onClick={() =>
                  act(
                    () => funds.ballot(sandbox, as, c.vote_id, "no"),
                    "Đã bầu Không",
                  )
                }
              >
                Không
              </button>
            </div>
          )}
        </div>
      ))}
      <ActionNote message={message} />
    </section>
  );
}

/** Lịch trình: mỗi ngày một dòng thời gian, điểm tham quan và hoạt động xếp theo giờ (02/12). */
function Itinerary({
  plan,
  sandbox,
  as,
}: {
  plan: TripPlan;
  sandbox: Sandbox;
  as: string;
}) {
  // Vuốt một điểm sang trái → nút "Đổi địa điểm" (03/12): mở thẻ chọn điểm thay ngay dưới điểm đó; chọn xong mở phiếu cho cả nhóm.
  const [card, setCard] = useState<Extract<
    AgentReply,
    { type: "sight_change" }
  > | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const open = async (id: string) => {
    setNote(null);
    try {
      const r = await funds.sightOptions(sandbox, as, plan.fund_id, id);
      if (r.type === "sight_change") setCard(r);
      else setNote(r.type ? r.text : null);
    } catch (e) {
      setNote(e instanceof Error ? e.message : "Lỗi");
    }
  };
  if (!plan.plan_days) return null;
  return (
    <section className="space-y-3">
      {plan.can_edit && (
        <p className="flex items-center gap-1.5 text-[11px] text-neutral-500">
          <Icon name="arrow" className="h-3.5 w-3.5 rotate-180" />
          Vuốt một địa điểm sang trái để đổi sang điểm khác ở {plan.destination}
          .
        </p>
      )}
      {note && (
        <p className="rounded-xl bg-sky-50 p-2 text-xs text-sky-900">{note}</p>
      )}
      {plan.plan_days.map((d, i) => (
        <div
          key={d.title}
          className="overflow-hidden rounded-2xl bg-white shadow-sm ring-1 ring-neutral-100"
        >
          <div className="flex items-center gap-2 border-b border-neutral-100 bg-neutral-50 px-3 py-2">
            <span className="rounded-full bg-brand-600 px-2 py-0.5 text-[11px] font-semibold text-white">
              Ngày {i + 1}
            </span>
            <p className="text-sm font-medium">
              {d.title.replace(/^Ngày \d+:\s*/, "")}
            </p>
          </div>
          {d.activities.some((a) => typeof a === "string") && (
            <p className="px-3 pt-2 text-[11px] text-amber-700">
              Kế hoạch tạo trước khi có giờ cho từng hoạt động. Nhắn agent sửa
              kế hoạch để có khung giờ.
            </p>
          )}
          <ol className="px-3 py-2">
            {dayTimeline(d).map((row, k) => (
              <li key={k} className="grid grid-cols-[64px_1fr] gap-2 py-1.5">
                <div className="text-right text-xs tabular-nums">
                  <span
                    className={
                      row.kind === "stop"
                        ? "font-semibold text-brand-700"
                        : "text-neutral-500"
                    }
                  >
                    {row.start || "–"}
                  </span>
                  {row.end && (
                    <span className="block text-[11px] text-neutral-400">
                      {row.end}
                    </span>
                  )}
                </div>
                <div
                  className={`relative border-l-2 pl-3 ${row.kind === "stop" ? "border-brand-200" : "border-neutral-100"}`}
                >
                  <span
                    className={`absolute -left-[5px] top-1.5 h-2 w-2 rounded-full ${row.kind === "stop" ? "bg-brand-600" : "bg-neutral-300"}`}
                  />
                  {row.kind === "stop" ? (
                    <div className="space-y-1.5">
                      <SwipeRow
                        label="Đổi địa điểm"
                        disabled={!plan.can_edit}
                        onAction={() => open(row.stop.catalog_id)}
                      >
                        <div className="space-y-1 rounded-lg bg-brand-50/60 px-2 py-1.5">
                          <p className="text-sm font-medium leading-snug">
                            {row.stop.name}
                          </p>
                          <p className="mt-0.5 flex flex-wrap gap-x-3 gap-y-0.5 text-[11px] text-neutral-600">
                            <span className="flex items-center gap-1">
                              <Icon
                                name="ticket"
                                className="h-3.5 w-3.5 text-neutral-400"
                              />
                              {row.stop.price > 0
                                ? `${vnd(row.stop.price)}/người`
                                : "Miễn phí"}
                            </span>
                            <span className="flex items-center gap-1">
                              <Icon
                                name="timer"
                                className="h-3.5 w-3.5 text-neutral-400"
                              />
                              {duration(row.stop.duration_min)}
                            </span>
                            {row.stop.area && (
                              <span className="flex items-center gap-1">
                                <Icon
                                  name="pin"
                                  className="h-3.5 w-3.5 text-neutral-400"
                                />
                                {row.stop.area}
                              </span>
                            )}
                          </p>
                          <SightCard
                            media={row.stop.media}
                            name={row.stop.name}
                            destination={plan.destination}
                          />
                        </div>
                      </SwipeRow>
                      {card && card.from_id === row.stop.catalog_id && (
                        <SightChange
                          reply={card}
                          sandbox={sandbox}
                          as={as}
                          onCancel={() => setCard(null)}
                          onDone={(t) => {
                            setCard(null);
                            setNote(t);
                          }}
                        />
                      )}
                    </div>
                  ) : (
                    <p className="pt-0.5 text-xs text-neutral-700">
                      {row.title}
                    </p>
                  )}
                </div>
              </li>
            ))}
          </ol>
        </div>
      ))}
      {plan.plan_days.some((d) => d.stops?.length) && (
        <p className="text-[11px] text-neutral-500">
          Giá vé là giá tham khảo (người lớn), có nguồn, có thể thay đổi. Giờ là
          gợi ý: 30 phút di chuyển giữa các điểm, nghỉ trưa 11:30–13:00; giờ ăn,
          nghỉ do agent gợi ý.
        </p>
      )}
    </section>
  );
}

/** Nhóm của màn Dự toán (03/12): theo thứ tự đi lại → chỗ ở → ăn uống → vui chơi → dự phòng. */
const budgetGroups: [string, string, string][] = [
  ["transport", "Đi lại", "bus"],
  ["stay", "Chỗ ở", "map"],
  ["food", "Ăn uống", "receipt"],
  ["activity", "Vui chơi", "ticket"],
];

/** "Về: Phương Nam · xe giường nằm 20:30 → 03:30 (+1 ngày)" → ["Về · Phương Nam · xe giường nằm", "20:30 → 03:30 (+1 ngày)"]. */
function splitLine(name: string): [string, string] {
  const m = name.match(/^(?:(Đi|Về): )?(.*?)\s(\d{2}:\d{2} → \d{2}:\d{2}.*)$/);
  if (!m) return [name, ""];
  return [m[1] ? `${m[1]} · ${m[2]}` : m[2], m[3]];
}

/**
 * Dự toán (03/12): gom theo nhóm, mỗi nhóm một thẻ có icon và tổng riêng; mỗi món một dòng, giờ chuyến tách dòng phụ,
 * trạng thái là viên màu (đã mua / đặt được trong ví / ước tính). Tổng và dự phòng ở thẻ cuối, nổi bật.
 */
function Budget({ plan }: { plan: TripPlan }) {
  const live = plan.items.filter((i) => i.status !== "cancelled");
  const buffer = live.filter((i) => i.category === "buffer");
  const bought = live
    .filter((i) => i.status === "purchased")
    .reduce((s, i) => s + i.est_amount, 0);
  return (
    <div className="space-y-3">
      <section className="rounded-2xl bg-brand-700 p-4 text-white shadow-sm">
        <p className="text-[11px] uppercase tracking-wide opacity-80">
          Tổng dự toán (ước tính)
        </p>
        <p className="mt-0.5 text-2xl font-bold tabular-nums">
          {vnd(plan.total)}
        </p>
        <div className="mt-2 flex flex-wrap gap-x-4 gap-y-1 text-xs opacity-90">
          <span>
            {vnd(Math.round(plan.total / Math.max(plan.people, 1)))}/người
          </span>
          {buffer[0] && <span>gồm {buffer[0].name.toLowerCase()}</span>}
          {bought > 0 && <span>đã mua {vnd(bought)}</span>}
        </div>
      </section>
      {budgetGroups.map(([cat, label, icon]) => {
        const rows = live.filter((i) => i.category === cat);
        if (rows.length === 0) return null;
        const sum = rows.reduce((s, i) => s + i.est_amount, 0);
        return (
          <section
            key={cat}
            className="overflow-hidden rounded-2xl bg-white shadow-sm ring-1 ring-neutral-100"
          >
            <header className="flex items-center gap-2 border-b border-neutral-100 px-3 py-2">
              <span className="grid h-7 w-7 place-items-center rounded-lg bg-brand-50 text-brand-700">
                <Icon name={icon} className="h-4 w-4" />
              </span>
              <span className="text-sm font-semibold">{label}</span>
              <span className="ml-auto text-sm font-semibold tabular-nums">
                {vnd(sum)}
              </span>
            </header>
            <ul className="divide-y divide-neutral-100">
              {rows.map((i) => {
                const [title, sub] = splitLine(i.name);
                return (
                  <li key={i.id} className="flex items-start gap-3 px-3 py-2">
                    <div className="min-w-0 flex-1">
                      <p className="text-[13px] leading-snug">{title}</p>
                      <p className="mt-0.5 flex flex-wrap items-center gap-1.5 text-[11px] text-neutral-500">
                        {sub && <span className="tabular-nums">{sub}</span>}
                        {i.status === "purchased" ? (
                          <span className="inline-flex items-center gap-0.5 rounded-full bg-emerald-50 px-1.5 py-0.5 font-medium text-emerald-700">
                            <Icon name="check" className="h-3 w-3" />
                            Đã mua
                          </span>
                        ) : i.bookable ? (
                          <span className="rounded-full bg-sky-50 px-1.5 py-0.5 font-medium text-sky-700">
                            Đặt được trong ví
                          </span>
                        ) : (
                          <span className="rounded-full bg-neutral-100 px-1.5 py-0.5 text-neutral-600">
                            Ước tính
                          </span>
                        )}
                      </p>
                    </div>
                    <span className="shrink-0 text-[13px] font-medium tabular-nums">
                      {vnd(i.est_amount)}
                    </span>
                  </li>
                );
              })}
            </ul>
          </section>
        );
      })}
      {buffer.length > 0 && (
        <section className="flex items-center gap-2 rounded-2xl bg-white px-3 py-2.5 shadow-sm ring-1 ring-neutral-100">
          <span className="grid h-7 w-7 place-items-center rounded-lg bg-amber-50 text-amber-700">
            <Icon name="shield" className="h-4 w-4" />
          </span>
          <span className="text-sm font-semibold">{buffer[0].name}</span>
          <span className="ml-auto text-sm font-semibold tabular-nums">
            {vnd(buffer.reduce((s, i) => s + i.est_amount, 0))}
          </span>
        </section>
      )}
      <p className="text-[11px] text-neutral-500">
        Giá vé, chỗ ở, ăn uống là giá tham khảo có nguồn; quỹ mua theo giá thật
        lúc đặt.
      </p>
    </div>
  );
}

function Pact({
  plan,
  fund,
  sandbox,
  as,
}: {
  plan: TripPlan;
  fund: Fund | null;
  sandbox: Sandbox;
  as: string;
}) {
  const { run: act, message } = useAction();
  if (!plan.pact) return null;
  return (
    <div className="rounded-xl bg-neutral-50 p-3 text-xs">
      <p className="font-medium">
        Giao kèo · {plan.pact_accepted}/{plan.people} người đã vào kèo
      </p>
      <ul className="mt-1 list-disc pl-4 text-neutral-700">
        <li>
          {plan.pact.one_time ? (
            <>
              Góp 1 lần {vnd(plan.pact.monthly_amount)}, hạn{" "}
              {dateVn(plan.pact.lock_sim)}; đủ tiền là mua vé
            </>
          ) : (
            <>
              Góp {vnd(plan.pact.monthly_amount)}/tháng vào ngày{" "}
              {plan.pact.collect_day}, {plan.pact.months} tháng; chốt tiền{" "}
              {dateVn(plan.pact.lock_sim)}
            </>
          )}
        </li>
        {plan.pact.leave.map((l) => (
          <li key={l}>{l}</li>
        ))}
        <li>{plan.pact.late}</li>
        <li>{plan.pact.amend}</li>
      </ul>
      {plan.pact_accepted_by_me ? (
        <p className="mt-2 inline-flex items-center gap-1.5 rounded-full bg-emerald-50 px-2.5 py-1 font-medium text-emerald-700">
          <Icon name="circle-check" className="h-3.5 w-3.5" />
          Bạn đã vào kèo
        </p>
      ) : (
        <button
          className="btn-primary mt-2"
          onClick={() =>
            act(
              () => funds.acceptPact(sandbox, as, plan.fund_id),
              PACT_ACCEPTED,
            )
          }
        >
          Tôi đồng ý giao kèo
        </button>
      )}
      {fund &&
        fund.my_role !== "owner" &&
        ["collecting", "pre_trip"].includes(plan.phase) && (
          <button
            className="btn-ghost mt-2 block"
            onClick={() =>
              act(
                () => funds.leave(sandbox, as, plan.fund_id),
                "Đã tính số hoàn. Xem thẻ xác nhận trong tab Chat.",
              )
            }
          >
            Tôi không đi nữa
          </button>
        )}
      {/* 03/12: vào kèo xong đã có nhãn "Bạn đã vào kèo", không lặp thêm câu báo thành công. */}
      {message?.text !== PACT_ACCEPTED && <ActionNote message={message} />}
    </div>
  );
}

const PACT_ACCEPTED = "Bạn đã vào kèo";

/**
 * Phiếu chọn mức dự phòng (quyết định 02/12): 5% / 10% / 20% và một mức chủ quỹ tự điền 0–30%. Mở cùng phiếu kế
 * hoạch; đủ người bầu hoặc hết hạn thì mức nhiều phiếu nhất thắng, hòa thì chủ quỹ quyết. Chọn xong mới lập quỹ.
 */
function BufferVote({
  plan,
  fund,
  sandbox,
  as,
}: {
  plan: TripPlan;
  fund: Fund | null;
  sandbox: Sandbox;
  as: string;
}) {
  const v = plan.buffer_vote!;
  const { run: act, message, busy } = useAction();
  const [pct, setPct] = useState("");
  const open = v.status === "open";
  const owner = fund?.my_role === "owner";
  const total = v.options.reduce((s, o) => s + o.count, 0);
  const winner = v.options.find((o) => o.key === v.result);
  const n = Number(pct);
  const pctOk = pct !== "" && Number.isInteger(n) && n >= 0 && n <= 30;

  return (
    <section className="rounded-2xl bg-white p-3 shadow-sm ring-1 ring-neutral-100">
      <div className="flex items-center justify-between gap-2">
        <p className="flex items-center gap-1.5 font-semibold">
          <Icon name="shield" className="h-4 w-4 text-brand-600" />
          Mức dự phòng
        </p>
        <span className="text-[11px] text-neutral-500">
          {open
            ? `${total}/${plan.people} đã chọn`
            : winner
              ? `Nhóm chọn ${winner.pct}%`
              : "Chủ quỹ quyết"}
        </span>
      </div>
      <p className="mt-1 text-[11px] text-neutral-500">
        Quỹ dự trù thêm so với dự toán, phòng khi giá đổi hoặc phát sinh.
      </p>
      {open && !v.my_choice && (
        <p className="mt-2 rounded-lg bg-amber-50 px-2.5 py-1.5 text-xs font-medium text-amber-900">
          Bạn chưa chọn. Chọn một mức bên dưới, đủ người chọn thì nhóm mới lập
          quỹ và có số tiền cần góp.
        </p>
      )}
      <ul className="mt-2 space-y-1.5">
        {[...v.options]
          .sort((x, y) => x.pct - y.pct)
          .map((o) => {
            const mine = v.my_choice === o.key;
            const won = !open && v.result === o.key;
            return (
              <li key={o.key}>
                <button
                  className={`flex w-full items-center gap-2 rounded-xl border px-3 py-2 text-left text-xs ${
                    won
                      ? "border-emerald-300 bg-emerald-50"
                      : mine
                        ? "border-brand-300 bg-brand-50"
                        : "border-neutral-200"
                  } ${open ? "hover:bg-brand-50" : "cursor-default"}`}
                  disabled={!open || busy}
                  onClick={() =>
                    act(
                      () => funds.ballot(sandbox, as, v.vote_id, o.key),
                      `Đã chọn dự phòng ${o.pct}%`,
                    )
                  }
                >
                  {won || mine ? (
                    <Icon
                      name="circle-check"
                      className={`h-4 w-4 shrink-0 ${won ? "text-emerald-600" : "text-brand-600"}`}
                    />
                  ) : (
                    <span className="h-4 w-4 shrink-0 rounded-full border-2 border-neutral-300" />
                  )}
                  <span className="flex-1">{optionParts(o.label)[0]}</span>
                  {optionParts(o.label)[1] && (
                    <span className="font-semibold tabular-nums">
                      {optionParts(o.label)[1]}
                    </span>
                  )}
                  <span className="shrink-0 tabular-nums text-neutral-500">
                    {o.count} phiếu
                  </span>
                </button>
              </li>
            );
          })}
      </ul>
      {open && owner && !v.options.some((o) => o.key === "d") && (
        <div className="mt-2 flex items-center gap-2 text-xs">
          <input
            className="input w-20"
            inputMode="numeric"
            placeholder="15"
            value={pct}
            onChange={(e) => setPct(e.target.value.replace(/[^0-9]/g, ""))}
            aria-label="Mức dự phòng tự điền (%)"
          />
          <span>%</span>
          <button
            className="btn-ghost"
            disabled={!pctOk || busy}
            onClick={() =>
              act(
                () => funds.customOption(sandbox, as, v.vote_id, n),
                `Đã thêm mức ${n}% vào phiếu`,
              )
            }
          >
            Thêm mức khác (0–30%)
          </button>
        </div>
      )}
      <ActionNote message={message} />
    </section>
  );
}

/**
 * Đổi budget (quyết định 02/12): nhóm bầu 1 trong 3 gói Tiết kiệm / Cân bằng / Xịn (khác ở chỗ ở, ăn uống, điểm vui
 * chơi). Một vòng: gói thắng là kế hoạch, hòa thì chủ quỹ quyết. Lịch trình bên dưới là của gói đề xuất cho tới khi có
 * gói thắng.
 */
function PackageVote({
  plan,
  sandbox,
  as,
}: {
  plan: TripPlan;
  sandbox: Sandbox;
  as: string;
}) {
  const v = plan.package_vote!;
  const { run: act, message, busy } = useAction();
  const open = v.status === "open";
  const cast = v.options.reduce((s, o) => s + o.count, 0);
  const tierNote = [
    "Homestay · ăn bình dân · điểm rẻ, miễn phí",
    "Khách sạn 3 sao · tầm trung · 1 điểm đinh",
    "4–5 sao, resort · nhà hàng · nhiều điểm xịn",
  ];

  return (
    <section className="rounded-2xl bg-white p-3 shadow-sm ring-1 ring-neutral-100">
      <div className="flex items-center justify-between gap-2">
        <p className="flex items-center gap-1.5 font-semibold">
          <Icon name="sliders" className="h-4 w-4 text-brand-600" />
          Chọn gói
        </p>
        <span className="text-[11px] text-neutral-500">
          {open
            ? `${cast}/${plan.people} đã chọn`
            : v.result
              ? "Nhóm đã chọn"
              : "Chủ quỹ quyết"}
        </span>
      </div>
      {open && (
        <p className="mt-1 text-[11px] text-neutral-500">
          Lịch trình bên dưới là của gói đề xuất, đổi theo gói nhóm chọn.
        </p>
      )}
      <div className="mt-2 grid gap-2">
        {v.options.map((o) => {
          const mine = v.my_choice === o.key;
          const won = !open && v.result === o.key;
          return (
            <button
              key={o.key}
              className={`rounded-xl border p-3 text-left ${
                won
                  ? "border-emerald-300 bg-emerald-50"
                  : mine
                    ? "border-brand-400 bg-brand-50"
                    : "border-neutral-200"
              } ${open ? "hover:bg-brand-50" : "cursor-default"}`}
              disabled={!open || busy}
              onClick={() =>
                act(
                  () => funds.ballot(sandbox, as, v.vote_id, o.key),
                  `Đã chọn gói ${o.name}`,
                )
              }
            >
              <div className="flex items-center justify-between gap-2">
                <span className="flex items-center gap-1.5 text-sm font-semibold">
                  {(won || mine) && (
                    <Icon
                      name="circle-check"
                      className={`h-4 w-4 ${won ? "text-emerald-600" : "text-brand-600"}`}
                    />
                  )}
                  {o.name}
                  {o.recommended && (
                    <span className="rounded-full bg-emerald-100 px-2 py-0.5 text-[10px] font-medium text-emerald-800">
                      vừa budget
                    </span>
                  )}
                  {!o.fits && (
                    <span className="rounded-full bg-amber-100 px-2 py-0.5 text-[10px] font-medium text-amber-800">
                      vượt budget
                    </span>
                  )}
                </span>
                <span className="text-[11px] text-neutral-500">
                  {o.count} phiếu
                </span>
              </div>
              <p className="mt-1 text-[11px] text-neutral-600">
                {tierNote[o.tier - 1]}
              </p>
              <p className="mt-1 text-xs">
                Dự toán <span className="font-semibold">{vnd(o.total)}</span> ·
                khoảng {vnd(o.per_person)}/người
              </p>
            </button>
          );
        })}
      </div>
      <ActionNote message={message} />
    </section>
  );
}

const clock = (m: number) =>
  `${String(Math.floor((m % 1440) / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;

/** Vé đi lại đã chọn (quyết định 02/12): cả nhóm thấy ngày, giờ đi → đến, nhà xe / hãng, giá mỗi người, tổng, đã đặt chưa. */
function Tickets({ plan }: { plan: TripPlan }) {
  return (
    <section className="rounded-2xl bg-white p-3 shadow-sm ring-1 ring-neutral-100">
      <p className="flex items-center gap-1.5 font-semibold">
        <Icon
          name={plan.tickets[0]?.kind === "flight" ? "plane" : "ticket"}
          className="h-4 w-4 text-brand-600"
        />
        Vé đi lại
      </p>
      <div className="mt-2 space-y-2">
        {plan.tickets.map((t) => (
          <div
            key={t.direction}
            className="rounded-xl border border-dashed border-brand-200 bg-brand-50/40 p-3 text-xs"
          >
            <div className="flex items-center justify-between gap-2">
              <span className="font-semibold text-brand-700">
                {t.direction === "out"
                  ? `Chiều đi · ${plan.origin} → ${plan.destination}`
                  : `Chiều về · ${plan.destination} → ${plan.origin}`}
              </span>
              <span
                className={`shrink-0 rounded-full px-2 py-0.5 text-[10px] font-medium ${
                  t.status === "purchased"
                    ? "bg-emerald-100 text-emerald-800"
                    : "bg-neutral-100 text-neutral-600"
                }`}
              >
                {t.status === "purchased" ? "đã đặt" : "chưa đặt"}
              </span>
            </div>
            <p className="mt-1 text-[11px] text-neutral-600">{t.name}</p>
            <div className="mt-2 flex items-end justify-between gap-2">
              <div>
                <p className="text-[11px] text-neutral-500">
                  {t.date_sim ? dateVn(t.date_sim) : "Ngày đi chưa chốt"}
                </p>
                <p className="text-base font-semibold tabular-nums">
                  {clock(t.depart_min)} → {clock(t.arrive_min)}
                  {t.arrive_min >= 1440 && (
                    <span className="ml-1 text-[11px] font-normal text-neutral-500">
                      (hôm sau)
                    </span>
                  )}
                </p>
              </div>
              <div className="text-right">
                <p className="text-[11px] text-neutral-500">
                  {vnd(t.price)}/người × {plan.people}
                </p>
                <p className="text-sm font-semibold tabular-nums">
                  {vnd(t.amount)}
                </p>
              </div>
            </div>
          </div>
        ))}
      </div>
      <p className="mt-2 text-[11px] text-neutral-500">
        Giá giả lập. Quỹ đủ tiền thì chủ quỹ bấm đặt ở mục “Cần đặt”.
      </p>
    </section>
  );
}

type Stop = NonNullable<PlanDay["stops"]>[number];
type TimelineRow =
  | { kind: "stop"; start: string; end: string; stop: Stop }
  | { kind: "activity"; start: string; end: string; title: string };

/** Ghép điểm tham quan (giờ do code xếp) và hoạt động (giờ agent gợi ý) thành một dòng thời gian theo giờ.
 * Kế hoạch cũ: hoạt động là chuỗi không có giờ → xếp cuối, ô giờ để "–". */
function dayTimeline(d: PlanDay): TimelineRow[] {
  const rows: TimelineRow[] = [
    ...(d.stops ?? []).map((s) => ({
      kind: "stop" as const,
      start: s.start,
      end: s.end,
      stop: s,
    })),
    ...d.activities.map((a) =>
      typeof a === "string"
        ? { kind: "activity" as const, start: "", end: "", title: a }
        : {
            kind: "activity" as const,
            start: a.time,
            end: a.end ?? "",
            title: a.title,
          },
    ),
  ];
  return rows.sort((x, y) => (x.start || "99").localeCompare(y.start || "99"));
}
