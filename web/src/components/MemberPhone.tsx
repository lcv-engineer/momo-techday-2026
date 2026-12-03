"use client";

import { FormEvent, useCallback, useEffect, useRef, useState } from "react";

import { BillView } from "@/components/BillView";
import { BookingList } from "@/components/BookingList";
import { FeedCard } from "@/components/FeedCard";
import { kindOf, MessageCard } from "@/components/MessageCard";
import { FundView } from "@/components/FundView";
import { Icon } from "@/components/Icon";
import {
  KickoffConfirm,
  KickoffSteps,
  Picked,
} from "@/components/KickoffConfirm";
import { OwnerView } from "@/components/OwnerView";
import { NeedTime } from "@/components/NeedTime";
import { Phone } from "@/components/Phone";
import { PlanView } from "@/components/PlanView";
import { SettleView } from "@/components/SettleView";
import { SightChange } from "@/components/SightChange";
import { TransportChange } from "@/components/TransportChange";
import { TravelView } from "@/components/TravelView";
import {
  AgentReply,
  api,
  CardCtx,
  FeedItem,
  Fund,
  funds,
  Group,
  KickoffForm,
  Sandbox,
  SeededUser,
  TripPlan,
  vnd,
} from "@/lib/api";

type Tab = "chat" | "fund" | "plan" | "manage" | "travel" | "bill" | "settle";

/** Câu mẫu khi khung chat còn trống (demo dễ theo). */
const SUGGESTIONS = [
  "nhóm mình đi Đà Lạt 3 ngày, mỗi người 3 triệu, đi sau 3 tháng",
  "đi Đà Nẵng 3 ngày, cả nhóm 20 triệu, tháng sau đi",
  "đi Nha Trang 2 ngày",
];

const tabIcon: Record<Tab, string> = {
  chat: "chat",
  fund: "wallet",
  plan: "map",
  manage: "shield",
  travel: "plane",
  bill: "receipt",
  settle: "scale",
};
type Bubble = { id: string; mine: boolean; text: string };

/** Hỏi tin mới mỗi 1,5 giây (TS §8). */
const POLL_MS = 1500;

function replyText(r: AgentReply): string {
  if (r.type) return r.text;
  if ("vote_id" in r) {
    const pay =
      r.card.months <= 1
        ? `góp 1 lần ${vnd(r.card.monthly_amount)}`
        : `${vnd(r.card.monthly_amount)}/tháng trong ${r.card.months} tháng`;
    return `Đã lên kế hoạch: dự toán ${vnd(r.card.total)}, mỗi người ${pay}. Cả nhóm vote ở tab Kế hoạch nhé.`;
  }
  return `Quỹ “${r.card.title}”: mỗi người ${vnd(r.card.amount_per_member)}, tổng ${vnd(r.card.total)}. Bấm Xác nhận để lập quỹ.`;
}

/** Tin đáng báo lên máy (03/12): việc đã thông qua / hoàn tất và nhắc giờ đi; tin chờ bầu, chờ xác nhận thì không. */
function notifies(m: FeedItem): boolean {
  const t = (m.card as { type?: string; status?: string } | null)?.type;
  if (t === "vote_result" || t === "purchased" || t === "trip_remind")
    return true;
  if (t === "complaint")
    return (m.card as { status?: string }).status === "refunded";
  if (t) return false;
  return /^(Quỹ “.*” đã lập|Đã đổi kế hoạch|Tới hạn chốt|Mức dự phòng|Nhóm chọn gói)/.test(
    m.text,
  );
}

export function MemberPhone({
  sandbox,
  user,
  fundId,
  onFundCreated,
}: {
  sandbox: Sandbox;
  user: SeededUser;
  fundId: string | null;
  onFundCreated: (id: string) => void;
}) {
  const [tab, setTab] = useState<Tab>("chat");
  const [feed, setFeed] = useState<FeedItem[]>([]);
  const [fund, setFund] = useState<Fund | null>(null);
  const [plan, setPlan] = useState<TripPlan | null>(null);
  const [bubbles, setBubbles] = useState<Bubble[]>([]);
  const [text, setText] = useState("");
  const [showForm, setShowForm] = useState(false);
  // Điểm đến mới: agent Tra cứu đang tra ở nền; xong hiện nút gửi lại form lên kèo.
  const [research, setResearch] = useState<{
    destination: string;
    form: KickoffForm;
    done: boolean;
  } | null>(null);
  // Agent hỏi lại 2 lần vẫn thiếu → form điền sẵn phần đã biết, phần thiếu để trống (không đoán).
  const [prefill, setPrefill] =
    useState<Extract<AgentReply, { type: "form" }>["prefill"]>(undefined);
  const [proposal, setProposal] = useState<string | null>(null);
  // "Chuyến sau đi đâu?": quỹ cũ mang tiền giữ lại sang chuyến mới lên kèo bằng form.
  const [carryFrom, setCarryFrom] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [openBill, setOpenBill] = useState<string | null>(null);
  const [askBills, setAskBills] = useState<
    { expense_id: string; merchant: string }[]
  >([]);
  const [booking, setBooking] = useState(false);
  const [transport, setTransport] = useState<Extract<
    AgentReply,
    { type: "transport_change" }
  > | null>(null);
  const [sightCard, setSightCard] = useState<Extract<
    AgentReply,
    { type: "sight_change" }
  > | null>(null);
  const [confirm, setConfirm] = useState<Extract<
    AgentReply,
    { type: "kickoff_confirm" }
  > | null>(null);
  // Mỗi thẻ mới một key: thẻ giữ lựa chọn trong state, không được dùng lại state của thẻ trước.
  const [confirmKey, setConfirmKey] = useState(0);
  // Các bước chọn chi tiết ở tab Kế hoạch (quyết định 02/12), mở từ nút "Chọn chi tiết ›" trên thẻ lên kèo.
  const [steps, setSteps] = useState<Picked | null>(null);
  // Số liệu thẻ đề xuất đang mở (gửi kèm tin nhắn) và budget mới agent đặt cho thẻ (02/12).
  const [cardCtx, setCardCtx] = useState<CardCtx | null>(null);
  // Nhóm (quyết định 02/12): chủ quỹ thêm người, nhận đề xuất; chưa vào nhóm thì chỉ thấy thông báo chờ.
  const [group, setGroup] = useState<Group | null>(null);
  const [usedSuggestions, setUsedSuggestions] = useState<string[]>([]);
  useEffect(() => {
    let live = true;
    const load = () =>
      api.group(sandbox, user.id).then(
        (g) => live && setGroup(g),
        () => {},
      );
    load();
    const t = setInterval(load, POLL_MS);
    return () => {
      live = false;
      clearInterval(t);
    };
  }, [sandbox, user.id]);
  const [budgetPatch, setBudgetPatch] = useState<{
    budget: number;
    scope: "per_person" | "total";
    n: number;
  } | null>(null);
  // "Đang kẹt": agent trả về khoản của chính người nhắn, hiện chia đợt / lùi hạn ngay trong chat.
  const [needTime, setNeedTime] = useState<string | null>(null);
  const showBill = (id: string) => {
    setOpenBill(id);
    setTab("bill");
  };

  const refresh = useCallback(async () => {
    if (!fundId) return;
    try {
      const [f, fd] = await Promise.all([
        funds.get(sandbox, user.id, fundId),
        funds.feed(sandbox, user.id, fundId),
      ]);
      setFund(f);
      setFeed(fd.items);
      setPlan(await funds.plan(sandbox, user.id, fundId).catch(() => null));
    } catch {
      /* chưa là thành viên quỹ này, hoặc mất kết nối: giữ dữ liệu cũ */
    }
  }, [sandbox, user.id, fundId]);

  // Thông báo kiểu điện thoại (03/12): mọi việc đã thông qua / hoàn tất (kết quả biểu quyết, đã mua vé, quỹ đã lập,
  // đã đổi kế hoạch, hoàn tiền, tự mua lúc chốt) và nhắc giờ đi → banner trên máy từng người. Chỉ tin mới sau lần tải
  // đầu; nhiều tin cùng lúc thì hiện tin mới nhất kèm số tin khác.
  const seenRemind = useRef<Set<string> | null>(null);
  const [notice, setNotice] = useState<{ item: FeedItem; more: number } | null>(
    null,
  );
  useEffect(() => {
    const worth = feed.filter(notifies);
    if (seenRemind.current === null) {
      if (feed.length) seenRemind.current = new Set(worth.map((m) => m.id));
      return;
    }
    const seen = seenRemind.current;
    const fresh = worth.filter((m) => !seen.has(m.id));
    worth.forEach((m) => seen.add(m.id));
    if (fresh.length > 0) {
      const latest = [...fresh]
        .sort((a, b) => a.created_at_sim.localeCompare(b.created_at_sim))
        .pop()!;
      setNotice({ item: latest, more: fresh.length - 1 });
    }
  }, [feed]);
  useEffect(() => {
    if (!notice) return;
    const t = setTimeout(() => setNotice(null), 8000);
    return () => clearTimeout(t);
  }, [notice]);

  useEffect(() => {
    seenRemind.current = null;
    setFund(null);
    setFeed([]);
    setPlan(null);
    refresh();
    const t = setInterval(refresh, POLL_MS);
    return () => clearInterval(t);
  }, [refresh]);

  const say = (mine: boolean, t: string) =>
    setBubbles((b) => [...b, { id: crypto.randomUUID(), mine, text: t }]);

  const send = async (e: FormEvent) => {
    e.preventDefault();
    const t = text.trim();
    if (!t) return;
    setText("");
    await ask(t);
  };

  /** Gửi một câu cho agent (ô nhắn, hoặc chủ quỹ bấm "Lên kế hoạch" trên đề xuất của thành viên). */
  const ask = async (t: string) => {
    say(true, t);
    setBusy(true);
    try {
      const res = await funds.agent(
        sandbox,
        user.id,
        t,
        fundId ?? undefined,
        confirm ? cardCtx : null,
      );
      if (res.reply.type === "card_budget") {
        const r = res.reply;
        setBudgetPatch((p) => ({
          budget: r.budget,
          scope: r.budget_scope,
          n: (p?.n ?? 0) + 1,
        }));
      }
      say(false, replyText(res.reply));
      if (res.reply.type === "researching") {
        setResearch({
          destination: res.reply.destination,
          form: res.reply.form,
          done: false,
        });
      }
      if (
        res.reply.type === "form" &&
        res.reply.forms.includes("kickoff_trip")
      ) {
        setPrefill(res.reply.prefill);
        setShowForm(true);
      }
      setAskBills(res.reply.type === "bill_ask" ? res.reply.bills : []);
      setNeedTime(
        res.reply.type === "need_time" ? res.reply.obligation_id : null,
      );
      // Câu ngoài luồng (trả lời dạng text) không xoá thẻ lên kèo đang mở.
      if (res.reply.type === "kickoff_confirm") {
        setConfirm(res.reply);
        setConfirmKey((k) => k + 1);
        setSteps(null);
      } else if (res.reply.type !== "text" && res.reply.type !== "card_budget")
        setConfirm(null);
      setBooking(res.reply.type === "booking_list");
      setTransport(res.reply.type === "transport_change" ? res.reply : null);
      setSightCard(res.reply.type === "sight_change" ? res.reply : null);
      if ("vote_id" in res.reply) {
        onFundCreated(res.reply.fund_id);
        setTab("plan");
      }
      if ("proposal_id" in res.reply) setProposal(res.reply.proposal_id);
    } catch (err) {
      say(false, err instanceof Error ? err.message : "Lỗi");
    } finally {
      setBusy(false);
    }
  };

  /** Gửi form lên kèo; điểm đến chưa có dữ liệu thì API trả "researching" và mình chờ agent Tra cứu. */
  const startKickoff = async (form: KickoffForm) => {
    setBusy(true);
    try {
      const r = (await funds.kickoff(sandbox, user.id, form)) as
        | { fund_id: string; type?: undefined }
        | Extract<AgentReply, { type: "researching" }>;
      setShowForm(false);
      if (r.type === "researching") {
        say(false, r.text);
        setResearch({ destination: r.destination, form: r.form, done: false });
        return;
      }
      setResearch(null);
      setCarryFrom(null);
      say(false, "Đã lên kế hoạch. Cả nhóm vote ở tab Kế hoạch nhé.");
      onFundCreated(r.fund_id);
      setTab("plan");
    } catch (err) {
      say(false, err instanceof Error ? err.message : "Lỗi");
    } finally {
      setBusy(false);
    }
  };

  const submitKickoff = async (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const d = new FormData(e.currentTarget);
    await startKickoff({
      destination: String(d.get("destination") ?? ""),
      days: Number(d.get("days")),
      budget_per_person: Number(d.get("budget")),
      depart_in_months: Number(d.get("months")),
      split_mode: d.get("split") === "items" ? "items" : "equal",
      ...(carryFrom ? { carry_from: carryFrom } : {}),
    });
  };

  // Hỏi tiến độ tra cứu mỗi 4 giây tới khi xong.
  useEffect(() => {
    if (!research || research.done) return;
    const t = setInterval(async () => {
      try {
        const st = await funds.research(sandbox, user.id, research.destination);
        if (st.status === "done") {
          setResearch((r) => (r ? { ...r, done: true } : r));
          say(
            false,
            `Đã có dữ liệu ${research.destination}: giá vé tham quan, chỗ ở, ăn uống, xe (giá tham khảo, có nguồn).`,
          );
        } else if (st.status === "failed") {
          setResearch(null);
          say(
            false,
            `Chưa tra được dữ liệu ${research.destination}: ${st.error ?? "lỗi"}. Bạn thử lại sau ít phút nhé.`,
          );
        }
      } catch {
        /* mất kết nối: hỏi lại lượt sau */
      }
    }, 4000);
    return () => clearInterval(t);
  }, [research, sandbox, user.id]);

  const isOwner = fund?.my_role === "owner";
  const waiting = feed.filter((m) => m.open).length;
  const tabs: [Tab, string][] = [
    ["chat", "Chat"],
    ["fund", "Quỹ"],
    ...(plan || steps ? ([["plan", "Kế hoạch"]] as [Tab, string][]) : []),
    ...(isOwner
      ? ([["manage", waiting ? `Quản lý (${waiting})` : "Quản lý"]] as [
          Tab,
          string,
        ][])
      : []),
    ...(plan?.phase === "traveling"
      ? ([["travel", "Đang đi"]] as [Tab, string][])
      : []),
    ...(fund ? ([["bill", "Bill"]] as [Tab, string][]) : []),
    // Tất toán luôn mở khi quỹ đã lập (03/12): giữa chuyến xem số dư tạm tính, góp thêm ngay nếu đang thiếu.
    ...(fund && fund.status !== "draft" && fund.status !== "cancelled"
      ? ([["settle", "Tất toán"]] as [Tab, string][])
      : []),
  ];

  return (
    <Phone
      banner={
        notice && (
          <button
            className="w-full rounded-2xl bg-white p-3 text-left shadow-2xl ring-1 ring-black/10"
            onClick={() => {
              setNotice(null);
              setTab(plan ? "plan" : "chat");
            }}
          >
            <span className="flex items-center gap-1.5 text-[10px] uppercase tracking-wide text-neutral-500">
              <span className="grid h-4 w-4 place-items-center rounded bg-brand-600 text-white">
                <Icon name="wallet" className="h-3 w-3" />
              </span>
              Thủ quỹ AI
              <span className="ml-auto normal-case tracking-normal">
                bây giờ
              </span>
            </span>
            <span className="mt-1 flex items-center gap-1 text-sm font-semibold text-neutral-900">
              <Icon
                name={kindOf(notice.item)[1]}
                className="h-4 w-4 text-brand-600"
              />
              {kindOf(notice.item)[0]}
            </span>
            <span className="mt-0.5 line-clamp-3 block text-xs text-neutral-700">
              {notice.item.text}
            </span>
            {notice.more > 0 && (
              <span className="mt-1 block text-[11px] text-neutral-500">
                và {notice.more} thông báo khác
              </span>
            )}
          </button>
        )
      }
      title={fund?.title}
      subtitle={user.name}
      role={fund?.my_role ?? (group?.my_role === "owner" ? "owner" : "member")}
      footer={
        <nav className="flex overflow-x-auto" aria-label="Các tab">
          {tabs.map(([k, label]) => (
            <button
              key={k}
              className={`flex min-w-[64px] flex-1 flex-col items-center gap-0.5 py-2 text-[11px] ${
                tab === k ? "font-semibold text-brand-700" : "text-neutral-500"
              }`}
              onClick={() => setTab(k)}
              aria-current={tab === k ? "page" : undefined}
            >
              <Icon
                name={tabIcon[k]}
                className={`h-5 w-5 ${tab === k ? "text-brand-600" : ""}`}
              />
              {label}
            </button>
          ))}
        </nav>
      }
    >
      {tab === "chat" && (
        <div className="flex h-full flex-col">
          <div className="flex-1 space-y-2 overflow-y-auto pb-2 text-sm">
            {group?.my_role === "none" && (
              <div className="rounded-xl bg-amber-50 p-3 text-xs text-amber-900">
                Bạn chưa ở trong nhóm. Chờ chủ quỹ thêm bạn vào nhóm để cùng lên
                kế hoạch và góp quỹ.
              </div>
            )}
            {group?.my_role === "owner" && group.contacts.length > 0 && (
              <div className="rounded-xl border border-neutral-200 bg-white p-3">
                <p className="flex items-center gap-1.5 text-xs font-semibold">
                  <Icon name="users" className="h-4 w-4 text-brand-600" />
                  Thêm thành viên vào nhóm ({group.members.length} người)
                </p>
                <p className="mt-0.5 text-[11px] text-neutral-500">
                  Bạn là chủ quỹ: thêm mọi người vào nhóm rồi lên kế hoạch cho
                  cả nhóm.
                </p>
                <div className="mt-2 flex flex-wrap gap-1">
                  {group.contacts.map((c) => (
                    <button
                      key={c.id}
                      className="btn-ghost text-xs"
                      onClick={() =>
                        api
                          .addMember(sandbox, user.id, c.id)
                          .then(() =>
                            api.group(sandbox, user.id).then(setGroup),
                          )
                      }
                    >
                      + {c.name}
                    </button>
                  ))}
                </div>
              </div>
            )}
            {group?.my_role === "owner" &&
              group.suggestions
                .filter((g) => !usedSuggestions.includes(g.id))
                .slice(0, 3)
                .map((g) => (
                  <div
                    key={g.id}
                    className="rounded-xl border border-brand-200 bg-brand-50 p-3 text-xs"
                  >
                    <p className="font-semibold">{g.from_name} đề xuất</p>
                    <p className="mt-0.5">“{g.text}”</p>
                    <div className="mt-2 flex gap-2">
                      <button
                        className="btn-primary text-xs"
                        disabled={busy}
                        onClick={() => {
                          setUsedSuggestions((u) => [...u, g.id]);
                          ask(g.text);
                        }}
                      >
                        Lên kế hoạch
                      </button>
                      <button
                        className="btn-ghost text-xs"
                        onClick={() => setUsedSuggestions((u) => [...u, g.id])}
                      >
                        Bỏ qua
                      </button>
                    </div>
                  </div>
                ))}
            {feed.length === 0 && bubbles.length === 0 && (
              <div className="grid h-full place-items-center text-center">
                <div className="space-y-2">
                  <p className="text-sm font-medium">
                    Nhắn Thủ quỹ AI một câu để bắt đầu
                  </p>
                  <p className="text-xs text-neutral-500">
                    Bấm một câu mẫu để điền vào ô nhắn:
                  </p>
                  {SUGGESTIONS.map((s) => (
                    <button
                      key={s}
                      className="block w-full rounded-xl border border-brand-100 bg-white px-3 py-2 text-left text-xs text-brand-700 hover:bg-brand-50"
                      onClick={() => setText(s)}
                    >
                      {s}
                    </button>
                  ))}
                </div>
              </div>
            )}
            {feed.map((m) => (
              <MessageCard key={m.id} item={m}>
                {m.status === "draft" && (
                  <button
                    className="btn-primary mt-1"
                    disabled={busy}
                    onClick={() =>
                      funds
                        .approveMessage(sandbox, user.id, m.id)
                        .then(refresh, (err) =>
                          say(
                            false,
                            err instanceof Error ? err.message : "Lỗi",
                          ),
                        )
                    }
                  >
                    Duyệt và gửi
                  </button>
                )}
                {m.card && (
                  <FeedCard
                    card={m.card}
                    sandbox={sandbox}
                    as={user.id}
                    voteState={m.vote_state}
                    proposalStatus={m.proposal_status}
                    blocked={m.blocked}
                    onOpenBill={showBill}
                    onOpenSettle={() => setTab("settle")}
                  />
                )}
              </MessageCard>
            ))}
            {bubbles.map((b) => (
              <p
                key={b.id}
                className={`max-w-[85%] whitespace-pre-line rounded-xl p-2 ${b.mine ? "ml-auto bg-neutral-900 text-white" : "bg-sky-50"}`}
              >
                {b.text}
              </p>
            ))}
            {askBills.length > 0 && (
              <div className="flex flex-wrap gap-2">
                {askBills.map((b) => (
                  <button
                    key={b.expense_id}
                    className="btn-ghost"
                    onClick={() => showBill(b.expense_id)}
                  >
                    Mở bill {b.merchant || "mới"}
                  </button>
                ))}
              </div>
            )}
            {needTime && (
              <NeedTime
                sandbox={sandbox}
                as={user.id}
                obligationId={needTime}
              />
            )}
            {confirm && (
              <KickoffConfirm
                key={confirmKey}
                patch={budgetPatch}
                onOpen={(p) => {
                  setSteps(p);
                  setTab("plan");
                }}
                reply={confirm}
                sandbox={sandbox}
                as={user.id}
                onCreated={(id) => {
                  setConfirm(null);
                  onFundCreated(id);
                  setTab("plan");
                }}
              />
            )}
            {sightCard && (
              <SightChange
                key={sightCard.text + (sightCard.from_id ?? "")}
                reply={sightCard}
                sandbox={sandbox}
                as={user.id}
                onDone={(t) => {
                  setSightCard(null);
                  say(false, t);
                  refresh();
                }}
              />
            )}
            {transport && (
              <TransportChange
                key={transport.text + transport.kinds.length}
                reply={transport}
                sandbox={sandbox}
                as={user.id}
                onDone={(t) => {
                  setTransport(null);
                  say(false, t);
                  refresh();
                }}
              />
            )}
            {booking && plan && fund && (
              <BookingList
                plan={plan}
                fund={fund}
                sandbox={sandbox}
                as={user.id}
              />
            )}
            {proposal && (
              <div className="rounded-xl bg-sky-50 p-2">
                <FeedCard
                  card={{
                    type: "proposal",
                    proposal_id: proposal,
                    intent: "create_fund",
                  }}
                  sandbox={sandbox}
                  as={user.id}
                />
              </div>
            )}
            {research && (
              <div className="rounded-xl border border-brand-100 bg-brand-50 p-2 text-xs">
                {research.done ? (
                  <button
                    className="btn-primary w-full"
                    disabled={busy}
                    onClick={() => startKickoff(research.form)}
                  >
                    Lên kế hoạch {research.destination}
                  </button>
                ) : (
                  <p className="flex items-center gap-2 text-brand-700">
                    <Icon name="spinner" className="h-4 w-4 animate-spin" />
                    Đang tra dữ liệu {research.destination} trên web (khoảng 1
                    phút)
                  </p>
                )}
              </div>
            )}
            {showForm && (
              <form
                key={JSON.stringify(prefill ?? null)}
                onSubmit={submitKickoff}
                className="space-y-2 rounded-xl border border-neutral-200 p-2"
              >
                <p className="text-xs font-medium">
                  {carryFrom
                    ? "Chuyến sau (mang theo tiền giữ lại)"
                    : "Lên kèo chuyến đi"}
                </p>
                <input
                  name="destination"
                  className="input"
                  placeholder="Điểm đến"
                  defaultValue={
                    prefill ? (prefill.destination ?? "") : "Đà Lạt"
                  }
                  required
                />
                <div className="flex gap-2">
                  <input
                    name="days"
                    type="number"
                    min={1}
                    max={14}
                    className="input"
                    placeholder="Số ngày"
                    defaultValue={prefill ? (prefill.days ?? "") : 3}
                    aria-label="Số ngày"
                    required
                  />
                  <input
                    name="months"
                    type="number"
                    min={1}
                    max={12}
                    className="input"
                    placeholder="Đi sau mấy tháng"
                    defaultValue={
                      prefill ? (prefill.depart_in_months ?? "") : 3
                    }
                    aria-label="Đi sau mấy tháng"
                    required
                  />
                </div>
                <input
                  name="budget"
                  type="number"
                  min={1}
                  className="input"
                  placeholder="Budget mỗi người"
                  defaultValue={
                    prefill
                      ? prefill.budget_scope === "per_person"
                        ? (prefill.budget ?? "")
                        : ""
                      : 3000000
                  }
                  aria-label="Budget mỗi người"
                  required
                />
                <select
                  name="split"
                  className="input"
                  defaultValue="items"
                  aria-label="Chia bill"
                >
                  <option value="items">Chia bill theo món</option>
                  <option value="equal">Chia đều</option>
                </select>
                <button className="btn-primary w-full" disabled={busy}>
                  Lên kế hoạch
                </button>
              </form>
            )}
          </div>
          <form
            onSubmit={send}
            className="flex gap-2 border-t border-neutral-200 pt-2"
          >
            <input
              className="input mt-0"
              value={text}
              onChange={(e) => setText(e.target.value)}
              placeholder="Nhắn cho Thủ quỹ AI…"
              aria-label="Tin nhắn cho agent"
            />
            <button
              className="btn-primary flex items-center gap-1.5"
              disabled={busy}
              aria-label="Gửi"
            >
              <Icon
                name={busy ? "spinner" : "send"}
                className={`h-4 w-4 ${busy ? "animate-spin" : ""}`}
              />
              Gửi
            </button>
          </form>
          <button
            className="mt-1 text-left text-xs text-neutral-500 underline"
            onClick={() => {
              setPrefill(undefined);
              setShowForm((s) => !s);
            }}
          >
            Điền form lên kèo
          </button>
        </div>
      )}
      {tab === "fund" &&
        (fund ? (
          <FundView fund={fund} sandbox={sandbox} as={user.id} plan={plan} />
        ) : (
          <p className="text-sm text-neutral-500">Chưa có quỹ.</p>
        ))}
      {/* Giữ màn chọn khi sang chat hỏi agent (vd budget) rồi quay lại: chỉ ẩn, không bỏ lựa chọn. */}
      {steps && confirm && (
        <div className={tab === "plan" ? "" : "hidden"}>
          <KickoffSteps
            key={`${confirmKey}-${steps.destination}-${steps.days}-${steps.going}`}
            reply={confirm}
            base={steps}
            sandbox={sandbox}
            as={user.id}
            onContext={setCardCtx}
            patch={budgetPatch}
            onBack={() => setTab("chat")}
            onCreated={(id) => {
              setSteps(null);
              setConfirm(null);
              onFundCreated(id);
              setTab("plan");
            }}
          />
        </div>
      )}
      {tab === "plan" && !steps && plan && (
        <PlanView plan={plan} fund={fund} sandbox={sandbox} as={user.id} />
      )}
      {tab === "manage" && fund && isOwner && (
        <OwnerView
          fund={fund}
          plan={plan}
          feed={feed}
          sandbox={sandbox}
          as={user.id}
          onOpenTab={setTab}
        />
      )}
      {tab === "travel" && fundId && (
        <TravelView sandbox={sandbox} as={user.id} fundId={fundId} />
      )}
      {tab === "settle" && fundId && fund && (
        <SettleView
          sandbox={sandbox}
          as={user.id}
          fundId={fundId}
          closed={fund.status === "closed"}
          onNextTrip={(from) => {
            setCarryFrom(from);
            setShowForm(true);
            setTab("chat");
          }}
        />
      )}
      {tab === "bill" && fundId && (
        <BillView
          sandbox={sandbox}
          as={user.id}
          fundId={fundId}
          openId={openBill}
          onOpen={setOpenBill}
        />
      )}
    </Phone>
  );
}
