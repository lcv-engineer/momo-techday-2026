"use client";

import { FormEvent, useCallback, useEffect, useState } from "react";

import { BillView } from "@/components/BillView";
import { FeedCard } from "@/components/FeedCard";
import { FundView } from "@/components/FundView";
import { KickoffConfirm } from "@/components/KickoffConfirm";
import { OwnerView } from "@/components/OwnerView";
import { Phone } from "@/components/Phone";
import { PlanView } from "@/components/PlanView";
import { SettleView } from "@/components/SettleView";
import { TravelView } from "@/components/TravelView";
import { AgentReply, FeedItem, Fund, funds, KickoffForm, Sandbox, SeededUser, TripPlan, vnd } from "@/lib/api";

type Tab = "chat" | "fund" | "plan" | "manage" | "travel" | "bill" | "settle";
type Bubble = { id: string; mine: boolean; text: string };

/** Hỏi tin mới mỗi 1,5 giây (TS §8). */
const POLL_MS = 1500;

function replyText(r: AgentReply): string {
  if (r.type) return r.text;
  if ("vote_id" in r) {
    return `Đã lên kế hoạch: dự toán ${vnd(r.card.total)}, mỗi người ${vnd(r.card.monthly_amount)}/tháng trong ${r.card.months} tháng. Cả nhóm vote ở tab Kế hoạch nhé.`;
  }
  return `Quỹ “${r.card.title}”: mỗi người ${vnd(r.card.amount_per_member)}, tổng ${vnd(r.card.total)}. Bấm Xác nhận để lập quỹ.`;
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
  // Agent hỏi lại 2 lần vẫn thiếu → form điền sẵn phần đã biết, phần thiếu để trống (không đoán).
  const [prefill, setPrefill] = useState<Extract<AgentReply, { type: "form" }>["prefill"]>(undefined);
  const [proposal, setProposal] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [openBill, setOpenBill] = useState<string | null>(null);
  const [askBills, setAskBills] = useState<{ expense_id: string; merchant: string }[]>([]);
  const [confirm, setConfirm] = useState<Extract<AgentReply, { type: "kickoff_confirm" }> | null>(null);
  const showBill = (id: string) => {
    setOpenBill(id);
    setTab("bill");
  };

  const refresh = useCallback(async () => {
    if (!fundId) return;
    try {
      const [f, fd] = await Promise.all([funds.get(sandbox, user.id, fundId), funds.feed(sandbox, user.id, fundId)]);
      setFund(f);
      setFeed(fd.items);
      setPlan(await funds.plan(sandbox, user.id, fundId).catch(() => null));
    } catch {
      /* chưa là thành viên quỹ này, hoặc mất kết nối: giữ dữ liệu cũ */
    }
  }, [sandbox, user.id, fundId]);

  useEffect(() => {
    setFund(null);
    setFeed([]);
    setPlan(null);
    refresh();
    const t = setInterval(refresh, POLL_MS);
    return () => clearInterval(t);
  }, [refresh]);

  const say = (mine: boolean, t: string) => setBubbles((b) => [...b, { id: crypto.randomUUID(), mine, text: t }]);

  const send = async (e: FormEvent) => {
    e.preventDefault();
    const t = text.trim();
    if (!t) return;
    setText("");
    say(true, t);
    setBusy(true);
    try {
      const res = await funds.agent(sandbox, user.id, t, fundId ?? undefined);
      say(false, replyText(res.reply));
      if (res.reply.type === "form" && res.reply.forms.includes("kickoff_trip")) {
        setPrefill(res.reply.prefill);
        setShowForm(true);
      }
      setAskBills(res.reply.type === "bill_ask" ? res.reply.bills : []);
      setConfirm(res.reply.type === "kickoff_confirm" ? res.reply : null);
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

  const submitKickoff = async (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const d = new FormData(e.currentTarget);
    const form: KickoffForm = {
      destination: String(d.get("destination") ?? ""),
      days: Number(d.get("days")),
      budget_per_person: Number(d.get("budget")),
      depart_in_months: Number(d.get("months")),
      split_mode: d.get("split") === "items" ? "items" : "equal",
    };
    setBusy(true);
    try {
      const r = (await funds.kickoff(sandbox, user.id, form)) as { fund_id: string };
      setShowForm(false);
      say(false, "Đã lên kế hoạch. Cả nhóm vote ở tab Kế hoạch nhé.");
      onFundCreated(r.fund_id);
      setTab("plan");
    } catch (err) {
      say(false, err instanceof Error ? err.message : "Lỗi");
    } finally {
      setBusy(false);
    }
  };

  const isOwner = fund?.my_role === "owner";
  const waiting = feed.filter((m) => m.open).length;
  const tabs: [Tab, string][] = [
    ["chat", "Chat"],
    ["fund", "Quỹ"],
    ...(plan ? ([["plan", "Kế hoạch"]] as [Tab, string][]) : []),
    ...(isOwner ? ([["manage", waiting ? `Quản lý (${waiting})` : "Quản lý"]] as [Tab, string][]) : []),
    ...(plan?.phase === "traveling" ? ([["travel", "Đang đi"]] as [Tab, string][]) : []),
    ...(fund ? ([["bill", "Bill"]] as [Tab, string][]) : []),
    ...(fund && ["confirming", "closed"].includes(fund.status) ? ([["settle", "Tất toán"]] as [Tab, string][]) : []),
  ];

  return (
    <Phone title={fund?.title} subtitle={user.name} role={fund?.my_role}>
      <nav className="-mx-4 -mt-4 mb-3 flex border-b border-neutral-200 text-sm">
        {tabs.map(([k, label]) => (
          <button
            key={k}
            className={`flex-1 py-2 ${tab === k ? "border-b-2 border-brand-600 font-medium text-brand-700" : "text-neutral-500"}`}
            onClick={() => setTab(k)}
          >
            {label}
          </button>
        ))}
      </nav>

      {tab === "chat" && (
        <div className="flex h-[470px] flex-col">
          <div className="flex-1 space-y-2 overflow-y-auto pb-2 text-sm">
            {feed.map((m) => (
              <div key={m.id} className={`rounded-xl p-2 ${m.private ? "bg-amber-50" : "bg-neutral-100"}`}>
                <p className="text-[10px] uppercase tracking-wide text-neutral-500">
                  {m.private ? "Tin riêng" : "Nhóm"}
                  {m.status === "draft" && " · nháp, chờ chủ quỹ duyệt"}
                </p>
                <p>{m.text}</p>
                {m.card && <FeedCard card={m.card} sandbox={sandbox} as={user.id} onOpenBill={showBill} onOpenSettle={() => setTab("settle")} />}
              </div>
            ))}
            {bubbles.map((b) => (
              <p key={b.id} className={`max-w-[85%] rounded-xl p-2 ${b.mine ? "ml-auto bg-neutral-900 text-white" : "bg-sky-50"}`}>
                {b.text}
              </p>
            ))}
            {askBills.length > 0 && (
              <div className="flex flex-wrap gap-2">
                {askBills.map((b) => (
                  <button key={b.expense_id} className="btn-ghost" onClick={() => showBill(b.expense_id)}>
                    Mở bill {b.merchant || "mới"}
                  </button>
                ))}
              </div>
            )}
            {confirm && (
              <KickoffConfirm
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
            {proposal && (
              <div className="rounded-xl bg-sky-50 p-2">
                <FeedCard card={{ type: "proposal", proposal_id: proposal, intent: "create_fund" }} sandbox={sandbox} as={user.id} />
              </div>
            )}
            {showForm && (
              <form
                key={JSON.stringify(prefill ?? null)}
                onSubmit={submitKickoff}
                className="space-y-2 rounded-xl border border-neutral-200 p-2"
              >
                <p className="text-xs font-medium">Lên kèo chuyến đi</p>
                <input
                  name="destination"
                  className="input"
                  placeholder="Điểm đến"
                  defaultValue={prefill ? (prefill.destination ?? "") : "Đà Lạt"}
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
                    defaultValue={prefill ? (prefill.depart_in_months ?? "") : 3}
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
                  defaultValue={prefill ? (prefill.budget_scope === "per_person" ? (prefill.budget ?? "") : "") : 3000000}
                  aria-label="Budget mỗi người"
                  required
                />
                <select name="split" className="input" defaultValue="items" aria-label="Chia bill">
                  <option value="items">Chia bill theo món</option>
                  <option value="equal">Chia đều</option>
                </select>
                <button className="btn-primary w-full" disabled={busy}>
                  Lên kế hoạch
                </button>
              </form>
            )}
          </div>
          <form onSubmit={send} className="flex gap-2 border-t border-neutral-200 pt-2">
            <input
              className="input mt-0"
              value={text}
              onChange={(e) => setText(e.target.value)}
              placeholder="Nhắn cho Thủ quỹ AI…"
              aria-label="Tin nhắn cho agent"
            />
            <button className="btn-primary" disabled={busy}>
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
      {tab === "fund" && (fund ? <FundView fund={fund} sandbox={sandbox} as={user.id} /> : <p className="text-sm text-neutral-500">Chưa có quỹ.</p>)}
      {tab === "plan" && plan && <PlanView plan={plan} fund={fund} sandbox={sandbox} as={user.id} />}
      {tab === "manage" && fund && isOwner && (
        <OwnerView fund={fund} plan={plan} feed={feed} sandbox={sandbox} as={user.id} onOpenTab={setTab} />
      )}
      {tab === "travel" && fundId && <TravelView sandbox={sandbox} as={user.id} fundId={fundId} />}
      {tab === "settle" && fundId && fund && <SettleView sandbox={sandbox} as={user.id} fundId={fundId} closed={fund.status === "closed"} />}
      {tab === "bill" && fundId && (
        <BillView sandbox={sandbox} as={user.id} fundId={fundId} openId={openBill} onOpen={setOpenBill} />
      )}
    </Phone>
  );
}
