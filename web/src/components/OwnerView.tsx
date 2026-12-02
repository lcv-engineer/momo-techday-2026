"use client";

import { FeedCard } from "@/components/FeedCard";
import { OwnerFundPanel } from "@/components/FundView";
import { nextPhase, phaseLabel } from "@/components/PlanView";
import { FeedItem, Fund, funds, Sandbox, TripPlan } from "@/lib/api";
import { ActionNote, useAction } from "@/lib/useAction";

/**
 * Tab Quản lý: gom mọi việc chỉ chủ quỹ làm, để demo thấy rõ vai trò chủ quỹ.
 * Việc chờ duyệt = thẻ trong luồng tin còn `open` (proposal còn chờ, hạng mục chưa mua).
 */
export function OwnerView({
  fund,
  plan,
  feed,
  sandbox,
  as,
  onOpenTab,
}: {
  fund: Fund;
  plan: TripPlan | null;
  feed: FeedItem[];
  sandbox: Sandbox;
  as: string;
  onOpenTab: (tab: "travel" | "settle") => void;
}) {
  const { run: act, message } = useAction();
  const waiting = feed.filter((m) => m.open && m.card);

  return (
    <div className="space-y-4 text-sm">
      <section>
        <p className="font-medium">Việc chờ bạn duyệt ({waiting.length})</p>
        {waiting.length === 0 && (
          <p className="text-xs text-neutral-500">
            Không có việc nào đang chờ.
          </p>
        )}
        <div className="mt-2 space-y-2">
          {waiting.map((m) => (
            <div
              key={m.id}
              className="rounded-xl border border-amber-200 bg-amber-50 p-2"
            >
              <p className="whitespace-pre-line">{m.text}</p>
              <FeedCard
                card={m.card!}
                sandbox={sandbox}
                as={as}
                proposalStatus={m.proposal_status}
              />
            </div>
          ))}
        </div>
      </section>

      <OwnerFundPanel fund={fund} sandbox={sandbox} as={as} />

      {plan && (
        <section className="rounded-xl border border-neutral-200 p-3">
          <p className="font-medium">Chuyến đi</p>
          <p className="text-xs text-neutral-500">
            Pha hiện tại: {phaseLabel[plan.phase] ?? plan.phase}
          </p>
          {nextPhase[plan.phase] && (
            <button
              className="btn-ghost mt-2"
              onClick={() =>
                act(
                  () =>
                    funds.setPhase(
                      sandbox,
                      as,
                      plan.fund_id,
                      nextPhase[plan.phase][0],
                    ),
                  "Đã chuyển pha",
                )
              }
            >
              {nextPhase[plan.phase][1]}
            </button>
          )}
          {plan.phase === "traveling" && (
            <button
              className="mt-2 block text-xs text-brand-700 underline"
              onClick={() => onOpenTab("travel")}
            >
              Bật quẹt chung từ quỹ cho từng người (tab Đang đi)
            </button>
          )}
          <ActionNote message={message} />
        </section>
      )}

      {["confirming", "closed"].includes(fund.status) && (
        <button
          className="text-xs text-brand-700 underline"
          onClick={() => onOpenTab("settle")}
        >
          Gửi lại bảng số dư, tất toán (tab Tất toán)
        </button>
      )}
    </div>
  );
}
