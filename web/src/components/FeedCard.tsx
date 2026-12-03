"use client";

import { useState } from "react";

import { BillConfirm } from "@/components/BillConfirm";
import { Icon } from "@/components/Icon";
import { NeedTime } from "@/components/NeedTime";
import { Card, dateVn, funds, Sandbox, swipe, vnd, VoteState } from "@/lib/api";
import { ActionNote, useAction } from "@/lib/useAction";

/** "Dự phòng 5%: dự toán X, mỗi người góp 560.000đ/tháng trong 4 tháng" → ["5%", "560.000đ/tháng"]. Nhãn
 * khác khuôn thì giữ nguyên ở cột trái. */
export function optionParts(label: string): [string, string] {
  const m = label.match(
    /^(?:Dự phòng )?(.+?):.*mỗi người (?:góp )?(?:1 lần )?([\d.]+đ(?:\/tháng)?)/,
  );
  return m ? [m[1], m[2]] : [label, ""];
}

export function FeedCard({
  card,
  sandbox,
  as,
  onOpenBill,
  onOpenSettle,
  voteState,
  proposalStatus,
  blocked,
}: {
  card: Card;
  sandbox: Sandbox;
  as: string;
  onOpenBill?: (expenseId: string) => void;
  onOpenSettle?: () => void;
  /** Trạng thái hiện tại của phiếu (luồng tin gửi kèm); không có thì hiện như phiếu còn mở. */
  voteState?: VoteState | null;
  /** Trạng thái hiện tại của thẻ yêu cầu; không có thì hiện nút như còn chờ. */
  proposalStatus?: "pending" | "confirmed" | "cancelled" | null;
  /** Thẻ mua không còn mua được (đã quá giờ chạy...): tắt nút, ghi lý do. */
  blocked?: string | null;
}) {
  const a = useAction();
  const note = <ActionNote message={a.message} />;

  switch (card.type) {
    case "vote": {
      const st = voteState;
      const optionLabel = (key: string | null) =>
        key === "yes"
          ? "Đồng ý"
          : key === "no"
            ? "Không"
            : (() => {
                const l =
                  card.options?.find((o) => o.key === key)?.label ?? key ?? "";
                const [k, v] = optionParts(l);
                return v ? `${k} · ${v}` : k;
              })();
      const tally = st
        ? card.options
          ? `${st.total} người đã chọn`
          : `${st.yes} đồng ý · ${st.no} không`
        : "";
      // Phiếu đã đóng: chỉ hiện kết quả, không còn nút (01/12: nút cũ khiến tưởng chưa biểu quyết).
      if (st && st.status !== "open") {
        const outcome: Record<string, [string, string, string]> = {
          passed: [
            card.options
              ? `Nhóm đã chọn: ${optionLabel(st.result)}`
              : "Đã thông qua",
            "circle-check",
            "bg-emerald-50 text-emerald-800",
          ],
          rejected: ["Không thông qua", "circle-x", "bg-rose-50 text-rose-800"],
          owner_decides: [
            "Hòa phiếu, chủ quỹ quyết định",
            "scale",
            "bg-amber-50 text-amber-800",
          ],
          cancelled: [
            "Đã hủy vì kế hoạch đã được thay",
            "ban",
            "bg-neutral-100 text-neutral-600",
          ],
        };
        const [label, icon, tone] = outcome[st.status] ?? [
          st.status,
          "info",
          "bg-neutral-100 text-neutral-600",
        ];
        return (
          <div className="mt-2.5 flex flex-wrap items-center gap-1.5 text-[11px]">
            <span
              className={`inline-flex items-center gap-1 rounded-full px-2 py-0.5 font-semibold ${tone}`}
            >
              <Icon name={icon} className="h-3.5 w-3.5 shrink-0" />
              {label}
            </span>
            <span className="text-neutral-500">
              Đã đóng
              {st.status !== "cancelled" && ` · ${tally}`}
              {st.my_choice && ` · bạn chọn ${optionLabel(st.my_choice)}`}
            </span>
          </div>
        );
      }
      // Còn mở, đã bầu: báo lựa chọn, chờ người khác; không hiện nút nữa.
      if (st?.my_choice) {
        return (
          <div className="mt-2.5 flex flex-wrap items-center gap-1.5 text-[11px]">
            <span className="inline-flex items-center gap-1 rounded-full bg-emerald-50 px-2 py-0.5 font-semibold text-emerald-800">
              <Icon name="circle-check" className="h-3.5 w-3.5 shrink-0" />
              Bạn đã chọn {optionLabel(st.my_choice)}
            </span>
            <span className="text-neutral-500">
              {tally} · hạn {dateVn(card.closes_at_sim)}
            </span>
          </div>
        );
      }
      return (
        <div className="mt-2">
          <p className="flex items-center gap-1.5 text-[11px] text-neutral-500">
            <span className="inline-flex items-center gap-1 rounded-full bg-amber-50 px-2 py-0.5 font-semibold text-amber-800">
              <Icon name="clock" className="h-3.5 w-3.5 shrink-0" />
              Đang mở
            </span>
            hạn {dateVn(card.closes_at_sim)}
            {st && ` · ${tally}`}
          </p>
          {card.options ? (
            <div className="mt-1 flex flex-col gap-1">
              {card.options.map((o) => (
                <button
                  key={o.key}
                  className="flex items-center justify-between gap-3 rounded-xl border border-neutral-200 bg-white px-3 py-2 text-left text-[13px] hover:border-brand-300 hover:bg-brand-50"
                  disabled={a.busy}
                  onClick={() =>
                    a.run(
                      () => funds.ballot(sandbox, as, card.vote_id, o.key),
                      `Bạn đã chọn: ${o.label}`,
                    )
                  }
                >
                  <span>{optionParts(o.label)[0]}</span>
                  <span className="font-semibold tabular-nums">
                    {optionParts(o.label)[1]}
                  </span>
                </button>
              ))}
            </div>
          ) : (
            <div className="mt-1 flex gap-2">
              <button
                className="btn-primary"
                disabled={a.busy}
                onClick={() =>
                  a.run(
                    () => funds.ballot(sandbox, as, card.vote_id, "yes"),
                    "Bạn đã chọn Đồng ý",
                  )
                }
              >
                Đồng ý
              </button>
              <button
                className="btn-ghost"
                disabled={a.busy}
                onClick={() =>
                  a.run(
                    () => funds.ballot(sandbox, as, card.vote_id, "no"),
                    "Bạn đã chọn Không",
                  )
                }
              >
                Không
              </button>
            </div>
          )}
          {note}
        </div>
      );
    }
    case "proposal":
      return (
        <ProposalButtons
          proposalId={card.proposal_id}
          status={proposalStatus}
          sandbox={sandbox}
          as={as}
        />
      );
    case "pact":
      return (
        <div className="mt-2 rounded-lg bg-white p-2 text-xs text-neutral-700">
          <p className="font-medium">Giao kèo chuyến {card.destination}</p>
          <ul className="mt-1 list-disc pl-4">
            <li>
              {card.pact.one_time
                ? `Góp 1 lần ${vnd(card.pact.monthly_amount)}`
                : `Góp ${vnd(card.pact.monthly_amount)}/tháng vào ngày ${card.pact.collect_day}, ${card.pact.months} tháng`}
            </li>
            <li>
              Chốt tiền {dateVn(card.pact.lock_sim)}, đi{" "}
              {dateVn(card.pact.depart_sim)}
            </li>
            {card.pact.leave.map((l) => (
              <li key={l}>{l}</li>
            ))}
            <li>{card.pact.late}</li>
            <li>{card.pact.amend}</li>
          </ul>
          <button
            className="btn-primary mt-2"
            disabled={a.busy}
            onClick={() =>
              a.run(
                () => funds.acceptPact(sandbox, as, card.fund_id),
                "Bạn đã vào kèo",
              )
            }
          >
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
            onClick={() =>
              a.run(
                () =>
                  funds.pay(sandbox, as, card.obligation_id, card.remaining),
                "Đã góp từ ví",
              )
            }
          >
            Góp {vnd(card.remaining)}
          </button>
          {(card.actions ?? ["pay", "need_time"]).includes("need_time") && (
            <NeedTime
              sandbox={sandbox}
              as={as}
              obligationId={card.obligation_id}
            />
          )}
          {note}
        </div>
      );
    case "purchase_ready":
      return (
        <PurchaseReady
          card={card}
          sandbox={sandbox}
          as={as}
          blocked={blocked}
        />
      );
    case "cash_confirm":
      return (
        <div className="mt-2 flex flex-wrap gap-2">
          <button
            className="btn-primary"
            disabled={a.busy}
            onClick={() =>
              a.run(
                () => funds.cashConfirm(sandbox, as, card.payment_id, true),
                "Đã xác nhận tiền mặt",
              )
            }
          >
            Tôi đã đưa {vnd(card.amount)}
          </button>
          <button
            className="btn-ghost"
            disabled={a.busy}
            onClick={() =>
              a.run(
                () => funds.cashConfirm(sandbox, as, card.payment_id, false),
                "Đã báo không đúng",
              )
            }
          >
            Không đúng
          </button>
          {note}
        </div>
      );
    case "bill_confirm":
      return (
        <>
          <BillConfirm
            sandbox={sandbox}
            as={as}
            expenseId={card.expense_id}
            compact
          />
          {onOpenBill && (
            <button
              className="btn-ghost mt-2"
              onClick={() => onOpenBill(card.expense_id)}
            >
              Xem bill
            </button>
          )}
        </>
      );
    case "bill":
    case "bill_duplicate":
      return onOpenBill ? (
        <button
          className="btn-ghost mt-2"
          onClick={() => onOpenBill(card.expense_id)}
        >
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
          <button
            className="btn-primary"
            disabled={a.busy}
            onClick={() =>
              a.run(
                () => swipe.approve(sandbox, as, card.expense_id),
                "Đã duyệt, quỹ đã trả",
              )
            }
          >
            Duyệt khoản quẹt
          </button>
          {note}
        </div>
      );
    default:
      return null;
  }
}

/**
 * Nút Xác nhận / Hủy của một yêu cầu chờ chủ quỹ. Đã xử lý (theo luồng tin hoặc vừa bấm ở đây) thì chỉ hiện
 * kết quả, không còn nút (01/12: thẻ cũ vẫn hiện nút, bấm lại bị báo "đã được xử lý").
 */
function ProposalButtons({
  proposalId,
  status,
  sandbox,
  as,
}: {
  proposalId: string;
  status?: "pending" | "confirmed" | "cancelled" | null;
  sandbox: Sandbox;
  as: string;
}) {
  const a = useAction();
  const [mine, setMine] = useState<"confirmed" | "cancelled" | null>(null);
  const shown =
    mine ?? (status === "confirmed" || status === "cancelled" ? status : null);
  if (shown) {
    const done = shown === "confirmed";
    return (
      <p
        className={`mt-2 flex items-center gap-1.5 rounded-lg px-3 py-2 text-xs font-semibold ${
          done
            ? "bg-emerald-50 text-emerald-800"
            : "bg-neutral-100 text-neutral-600"
        }`}
      >
        <Icon
          name={done ? "circle-check" : "ban"}
          className="h-4 w-4 shrink-0"
        />
        {done ? "Đã xác nhận" : "Đã hủy"}
      </p>
    );
  }
  return (
    <div className="mt-2">
      <div className="flex gap-2">
        <button
          className="btn-primary"
          disabled={a.busy}
          onClick={() =>
            a.run(async () => {
              await funds.confirm(sandbox, as, proposalId);
              setMine("confirmed");
            }, "Đã xác nhận")
          }
        >
          Xác nhận
        </button>
        <button
          className="btn-ghost"
          disabled={a.busy}
          onClick={() =>
            a.run(async () => {
              await funds.cancel(sandbox, as, proposalId);
              setMine("cancelled");
            }, "Đã hủy")
          }
        >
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
  blocked,
}: {
  card: Extract<Card, { type: "purchase_ready" }>;
  sandbox: Sandbox;
  as: string;
  blocked?: string | null;
}) {
  const a = useAction();
  const [proposal, setProposal] = useState<string | null>(null);
  const book = () =>
    a.run(async () => {
      const r = await funds.purchase(sandbox, as, card.plan_item_id);
      if (typeof r.proposal_id === "string") setProposal(r.proposal_id);
    }, "Đã gửi yêu cầu đặt");
  if (proposal)
    return <ProposalButtons proposalId={proposal} sandbox={sandbox} as={as} />;
  if (blocked)
    return (
      <div className="mt-2">
        <button className="btn-primary" disabled>
          Không còn đặt được
        </button>
        <p className="mt-1 text-xs text-gray-500">Vì {blocked}.</p>
      </div>
    );
  return (
    <div className="mt-2">
      <button className="btn-primary" disabled={a.busy} onClick={book}>
        Đặt bằng tiền quỹ · {vnd(card.amount)}
      </button>
      <ActionNote message={a.message} />
    </div>
  );
}
