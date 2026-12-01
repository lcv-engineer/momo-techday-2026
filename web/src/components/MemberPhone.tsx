"use client";

import { FormEvent, useCallback, useEffect, useState } from "react";

import { BillView } from "@/components/BillView";
import { FeedCard } from "@/components/FeedCard";
import { FundView } from "@/components/FundView";
import { KickoffConfirm } from "@/components/KickoffConfirm";
import { NeedTime } from "@/components/NeedTime";
import { Phone } from "@/components/Phone";
import { PlanView } from "@/components/PlanView";
import { SettleView } from "@/components/SettleView";
import { TravelView } from "@/components/TravelView";
import { AgentReply, FeedItem, Fund, funds, KickoffForm, Sandbox, SeededUser, TripPlan, vnd } from "@/lib/api";

type Tab = "chat" | "fund" | "plan" | "travel" | "bill" | "settle";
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
  const [proposal, setProposal] = useState<string | null>(null);
  // "Chuyến sau đi đâu?": quỹ cũ mang tiền giữ lại sang chuyến mới lên kèo bằng form.
  const [carryFrom, setCarryFrom] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [openBill, setOpenBill] = useState<string | null>(null);
  const [askBills, setAskBills] = useState<{ expense_id: string; merchant: string }[]>([]);
  const [confirm, setConfirm] = useState<Extract<AgentReply, { type: "kickoff_confirm" }> | null>(null);
  // Mỗi thẻ mới một key: thẻ giữ lựa chọn trong state, không được dùng lại state của thẻ trước.
  const [confirmKey, setConfirmKey] = useState(0);
  // "Đang kẹt": agent trả về khoản của chính người nhắn, hiện chia đợt / lùi hạn ngay trong chat.
  const [needTime, setNeedTime] = useState<string | null>(null);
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
      if (res.reply.type === "form") setShowForm(true);
      setAskBills(res.reply.type === "bill_ask" ? res.reply.bills : []);
      setNeedTime(res.reply.type === "need_time" ? res.reply.obligation_id : null);
      // Câu ngoài luồng (trả lời dạng text) không xoá thẻ lên kèo đang mở.
      if (res.reply.type === "kickoff_confirm") {
        setConfirm(res.reply);
        setConfirmKey((k) => k + 1);
      }
      else if (res.reply.type !== "text") setConfirm(null);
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
      ...(carryFrom ? { carry_from: carryFrom } : {}),
    };
    setBusy(true);
    try {
      const r = (await funds.kickoff(sandbox, user.id, form)) as { fund_id: string };
      setShowForm(false);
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

  const tabs: [Tab, string][] = [
    ["chat", "Chat"],
    ["fund", "Quỹ"],
    ...(plan ? ([["plan", "Kế hoạch"]] as [Tab, string][]) : []),
    ...(plan?.phase === "traveling" ? ([["travel", "Đang đi"]] as [Tab, string][]) : []),
    ...(fund ? ([["bill", "Bill"]] as [Tab, string][]) : []),
    ...(fund && ["confirming", "closed"].includes(fund.status) ? ([["settle", "Tất toán"]] as [Tab, string][]) : []),
  ];

  return (
    <Phone title={fund ? fund.title : "Thành viên"} subtitle={user.name}>
      <nav className="-mx-4 -mt-4 mb-3 flex border-b border-neutral-200 text-sm">
        {tabs.map(([k, label]) => (
          <button
            key={k}
            className={`flex-1 py-2 ${tab === k ? "border-b-2 border-neutral-900 font-medium" : "text-neutral-500"}`}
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
                {m.status === "draft" && (
                  <button
                    className="btn-primary mt-1"
                    disabled={busy}
                    onClick={() => funds.approveMessage(sandbox, user.id, m.id).then(refresh, (err) => say(false, err instanceof Error ? err.message : "Lỗi"))}
                  >
                    Duyệt và gửi
                  </button>
                )}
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
            {needTime && <NeedTime sandbox={sandbox} as={user.id} obligationId={needTime} />}
            {confirm && (
              <KickoffConfirm
                key={confirmKey}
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
              <form onSubmit={submitKickoff} className="space-y-2 rounded-xl border border-neutral-200 p-2">
                <p className="text-xs font-medium">{carryFrom ? "Chuyến sau (mang theo tiền giữ lại)" : "Lên kèo chuyến đi"}</p>
                <input name="destination" className="input" placeholder="Điểm đến" defaultValue="Đà Lạt" required />
                <div className="flex gap-2">
                  <input name="days" type="number" min={1} max={14} className="input" defaultValue={3} aria-label="Số ngày" />
                  <input name="months" type="number" min={1} max={12} className="input" defaultValue={3} aria-label="Đi sau mấy tháng" />
                </div>
                <input name="budget" type="number" min={1} className="input" defaultValue={3000000} aria-label="Budget mỗi người" />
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
          <button className="mt-1 text-left text-xs text-neutral-500 underline" onClick={() => setShowForm((s) => !s)}>
            Điền form lên kèo
          </button>
        </div>
      )}
      {tab === "fund" && (fund ? <FundView fund={fund} sandbox={sandbox} as={user.id} /> : <p className="text-sm text-neutral-500">Chưa có quỹ.</p>)}
      {tab === "plan" && plan && <PlanView plan={plan} fund={fund} sandbox={sandbox} as={user.id} />}
      {tab === "travel" && fundId && <TravelView sandbox={sandbox} as={user.id} fundId={fundId} />}
      {tab === "settle" && fundId && fund && <SettleView
          sandbox={sandbox}
          as={user.id}
          fundId={fundId}
          closed={fund.status === "closed"}
          onNextTrip={(from) => {
            setCarryFrom(from);
            setShowForm(true);
            setTab("chat");
          }}
        />}
      {tab === "bill" && fundId && (
        <BillView sandbox={sandbox} as={user.id} fundId={fundId} openId={openBill} onOpen={setOpenBill} />
      )}
    </Phone>
  );
}
