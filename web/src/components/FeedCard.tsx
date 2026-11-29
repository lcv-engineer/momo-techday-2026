"use client";

import { useState } from "react";

import { Card, dateVn, funds, Sandbox, vnd } from "@/lib/api";

const subjectLabel: Record<string, string> = {
  plan: "kế hoạch",
  destination: "điểm đến",
  expense: "khoản chi",
  purchase: "mua dịch vụ",
  shortfall: "phần còn thiếu",
};

/** Nút trên thẻ: gọi API một lần, hiện kết quả hoặc lỗi ngay dưới thẻ. */
function useAction() {
  const [state, setState] = useState<{ busy: boolean; done?: string; error?: string }>({ busy: false });
  const run = async (fn: () => Promise<unknown>, done: string) => {
    setState({ busy: true });
    try {
      await fn();
      setState({ busy: false, done });
    } catch (e) {
      setState({ busy: false, error: e instanceof Error ? e.message : "Lỗi" });
    }
  };
  return { ...state, run };
}

export function FeedCard({ card, sandbox, as }: { card: Card; sandbox: Sandbox; as: string }) {
  const a = useAction();
  const note = a.done ? (
    <p className="mt-2 text-xs text-emerald-700">{a.done}</p>
  ) : a.error ? (
    <p className="mt-2 text-xs text-rose-700">{a.error}</p>
  ) : null;

  switch (card.type) {
    case "vote":
      return (
        <div className="mt-2">
          <p className="text-xs text-neutral-500">
            Biểu quyết {subjectLabel[card.subject] ?? card.subject}, hạn {dateVn(card.closes_at_sim)}
          </p>
          <div className="mt-1 flex gap-2">
            <button className="btn-primary" disabled={a.busy} onClick={() => a.run(() => funds.ballot(sandbox, as, card.vote_id, "yes"), "Bạn đã chọn Đồng ý")}>
              Đồng ý
            </button>
            <button className="btn-ghost" disabled={a.busy} onClick={() => a.run(() => funds.ballot(sandbox, as, card.vote_id, "no"), "Bạn đã chọn Không")}>
              Không
            </button>
          </div>
          {note}
        </div>
      );
    case "proposal":
      return (
        <div className="mt-2">
          <div className="flex gap-2">
            <button className="btn-primary" disabled={a.busy} onClick={() => a.run(() => funds.confirm(sandbox, as, card.proposal_id), "Đã xác nhận")}>
              Xác nhận
            </button>
            <button className="btn-ghost" disabled={a.busy} onClick={() => a.run(() => funds.cancel(sandbox, as, card.proposal_id), "Đã hủy")}>
              Hủy
            </button>
          </div>
          {note}
        </div>
      );
    case "pact":
      return (
        <div className="mt-2 rounded-lg bg-white p-2 text-xs text-neutral-700">
          <p className="font-medium">Giao kèo chuyến {card.destination}</p>
          <ul className="mt-1 list-disc pl-4">
            <li>
              Góp {vnd(card.pact.monthly_amount)}/tháng vào ngày {card.pact.collect_day}, {card.pact.months} tháng
            </li>
            <li>Chốt tiền {dateVn(card.pact.lock_sim)}, đi {dateVn(card.pact.depart_sim)}</li>
            {card.pact.leave.map((l) => (
              <li key={l}>{l}</li>
            ))}
            <li>{card.pact.late}</li>
            <li>{card.pact.amend}</li>
          </ul>
          <button className="btn-primary mt-2" disabled={a.busy} onClick={() => a.run(() => funds.acceptPact(sandbox, as, card.fund_id), "Bạn đã vào kèo")}>
            Tôi đồng ý giao kèo
          </button>
          {note}
        </div>
      );
    case "remind":
      return (
        <div className="mt-2">
          <button className="btn-primary" disabled={a.busy} onClick={() => a.run(() => funds.pay(sandbox, as, card.obligation_id), "Đã góp từ ví")}>
            Góp {vnd(card.remaining)}
          </button>
          {note}
        </div>
      );
    case "cash_confirm":
      return (
        <div className="mt-2 flex flex-wrap gap-2">
          <button className="btn-primary" disabled={a.busy} onClick={() => a.run(() => funds.cashConfirm(sandbox, as, card.payment_id, true), "Đã xác nhận tiền mặt")}>
            Tôi đã đưa {vnd(card.amount)}
          </button>
          <button className="btn-ghost" disabled={a.busy} onClick={() => a.run(() => funds.cashConfirm(sandbox, as, card.payment_id, false), "Đã báo không đúng")}>
            Không đúng
          </button>
          {note}
        </div>
      );
    default:
      return null;
  }
}
