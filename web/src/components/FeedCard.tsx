"use client";

import { useState } from "react";

import { NeedTime } from "@/components/NeedTime";
import { Card, dateVn, funds, Sandbox, swipe, vnd } from "@/lib/api";
import { ActionNote, useAction } from "@/lib/useAction";

const subjectLabel: Record<string, string> = {
  plan: "kế hoạch",
  destination: "điểm đến",
  expense: "khoản chi",
  purchase: "mua dịch vụ",
  shortfall: "phần còn thiếu",
  rebalance: "cách bù tiền",
};

export function FeedCard({
  card,
  sandbox,
  as,
  onOpenBill,
  onOpenSettle,
}: {
  card: Card;
  sandbox: Sandbox;
  as: string;
  onOpenBill?: (expenseId: string) => void;
  onOpenSettle?: () => void;
}) {
  const a = useAction();
  const note = <ActionNote message={a.message} />;

  switch (card.type) {
    case "vote":
      return (
        <div className="mt-2">
          <p className="text-xs text-neutral-500">
            Biểu quyết {subjectLabel[card.subject] ?? card.subject}, hạn {dateVn(card.closes_at_sim)}
          </p>
          {card.options ? (
            <div className="mt-1 flex flex-col gap-1">
              {card.options.map((o) => (
                <button
                  key={o.key}
                  className="btn-ghost text-left"
                  disabled={a.busy}
                  onClick={() => a.run(() => funds.ballot(sandbox, as, card.vote_id, o.key), `Bạn đã chọn: ${o.label}`)}
                >
                  {o.label}
                </button>
              ))}
            </div>
          ) : (
            <div className="mt-1 flex gap-2">
              <button className="btn-primary" disabled={a.busy} onClick={() => a.run(() => funds.ballot(sandbox, as, card.vote_id, "yes"), "Bạn đã chọn Đồng ý")}>
                Đồng ý
              </button>
              <button className="btn-ghost" disabled={a.busy} onClick={() => a.run(() => funds.ballot(sandbox, as, card.vote_id, "no"), "Bạn đã chọn Không")}>
                Không
              </button>
            </div>
          )}
          {note}
        </div>
      );
    case "proposal":
      return <ProposalButtons proposalId={card.proposal_id} sandbox={sandbox} as={as} />;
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
        <div className="mt-2 flex flex-wrap gap-2">
          <button
            className="btn-primary"
            disabled={a.busy}
            onClick={() => a.run(() => funds.pay(sandbox, as, card.obligation_id, card.remaining), "Đã góp từ ví")}
          >
            Góp {vnd(card.remaining)}
          </button>
          {(card.actions ?? ["pay", "need_time"]).includes("need_time") && (
            <NeedTime sandbox={sandbox} as={as} obligationId={card.obligation_id} />
          )}
          {note}
        </div>
      );
    case "purchase_ready":
      return <PurchaseReady card={card} sandbox={sandbox} as={as} />;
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
    case "bill":
    case "bill_duplicate":
      return onOpenBill ? (
        <button className="btn-ghost mt-2" onClick={() => onOpenBill(card.expense_id)}>
          Xem bill
        </button>
      ) : null;
    case "settlement":
      return onOpenSettle ? (
        <button className="btn-ghost mt-2" onClick={onOpenSettle}>
          Xem tất toán
        </button>
      ) : null;
    case "swipe_approve":
      return card.by === as ? null : (
        <div className="mt-2">
          <button className="btn-primary" disabled={a.busy} onClick={() => a.run(() => swipe.approve(sandbox, as, card.expense_id), "Đã duyệt, quỹ đã trả")}>
            Duyệt khoản quẹt
          </button>
          {note}
        </div>
      );
    default:
      return null;
  }
}

/** Nút Xác nhận / Hủy của một proposal. */
function ProposalButtons({ proposalId, sandbox, as }: { proposalId: string; sandbox: Sandbox; as: string }) {
  const a = useAction();
  return (
    <div className="mt-2">
      <div className="flex gap-2">
        <button className="btn-primary" disabled={a.busy} onClick={() => a.run(() => funds.confirm(sandbox, as, proposalId), "Đã xác nhận")}>
          Xác nhận
        </button>
        <button className="btn-ghost" disabled={a.busy} onClick={() => a.run(() => funds.cancel(sandbox, as, proposalId), "Đã hủy")}>
          Hủy
        </button>
      </div>
      <ActionNote message={a.message} />
    </div>
  );
}

/** "Đủ tiền đặt X" (BL §7.5): chủ quỹ bấm đặt; vượt ngưỡng thì mở biểu quyết, không thì hiện nút xác nhận mua. */
function PurchaseReady({
  card,
  sandbox,
  as,
}: {
  card: Extract<Card, { type: "purchase_ready" }>;
  sandbox: Sandbox;
  as: string;
}) {
  const a = useAction();
  const [proposal, setProposal] = useState<string | null>(null);
  const book = () =>
    a.run(async () => {
      const r = await funds.purchase(sandbox, as, card.plan_item_id);
      if (typeof r.proposal_id === "string") setProposal(r.proposal_id);
    }, "Đã gửi yêu cầu đặt");
  if (proposal) return <ProposalButtons proposalId={proposal} sandbox={sandbox} as={as} />;
  return (
    <div className="mt-2">
      <button className="btn-primary" disabled={a.busy} onClick={book}>
        Đặt {card.name} · {vnd(card.amount)}
      </button>
      <ActionNote message={a.message} />
    </div>
  );
}
