"use client";

import { FeedCard } from "@/components/FeedCard";
import { Icon } from "@/components/Icon";
import { OwnerFundPanel } from "@/components/FundView";
import { nextPhase, phaseLabel } from "@/components/PlanView";
import { FeedItem, Fund, funds, Sandbox, TripPlan, vnd } from "@/lib/api";
import { ActionNote, useAction } from "@/lib/useAction";

/**
 * Tab Quản lý: gom mọi việc chỉ chủ quỹ làm, để demo thấy rõ vai trò chủ quỹ.
 * Việc chờ duyệt = thẻ trong luồng tin còn `open` (proposal còn chờ, hạng mục chưa mua).
 */
/** Việc của chủ quỹ viết ngắn (03/12): tiêu đề nói việc cần làm, một dòng chi tiết; nút do FeedCard. */
function taskOf(m: FeedItem): { icon: string; title: string; detail: string } {
  const c = m.card as {
    type?: string;
    intent?: string;
    name?: string;
    amount?: number;
  } | null;
  if (c?.type === "bill_confirm")
    return {
      icon: "receipt",
      title: "Xác nhận bill",
      detail: m.text.replace(/\s*Bạn kiểm tra giúp.*$/, ""),
    };
  if (c?.type === "purchase_ready") {
    const name = c.name ?? "";
    const leg = name.startsWith("Đi:")
      ? "chiều đi"
      : name.startsWith("Về:")
        ? "chiều về"
        : "";
    const what = name.replace(/^(Đi|Về): /, "");
    const plane = /máy bay|Air/i.test(name);
    return {
      icon: plane ? "plane" : leg ? "bus" : "ticket",
      title: leg ? `Đặt vé ${leg}` : `Đặt ${what}`,
      detail: `${leg ? `${what} · ` : ""}${vnd(c.amount ?? 0)} · quỹ đã đủ tiền`,
    };
  }
  const intent: Record<string, [string, string]> = {
    buy_all: ["Mua tất cả vé", "ticket"],
    create_trip_fund: ["Lập quỹ chuyến đi", "wallet"],
    purchase: ["Xác nhận mua bằng tiền quỹ", "ticket"],
    pay_expense: ["Chi bill từ quỹ", "receipt"],
    plan_change: ["Phiếu đổi kế hoạch hòa: bạn quyết", "scale"],
    rebalance: ["Chọn cách bù tiền", "scale"],
    leave: ["Thành viên xin rút", "users"],
    leave_approve: ["Duyệt thành viên rút", "users"],
  };
  const [title, icon] = intent[c?.intent ?? ""] ?? [
    "Việc cần bạn xác nhận",
    "info",
  ];
  // Câu chi tiết: bỏ phần "Bấm xác nhận…" ở cuối, chỉ giữ ý chính.
  const detail = m.text.replace(/\s*Bấm[^.]*\.?\s*$/i, "").trim();
  return { icon, title, detail };
}

/** Một câu cho chủ quỹ biết chuyến đang ở đâu (03/12). */
const phaseHint: Record<string, string> = {
  planning: "Nhóm đang bầu kế hoạch.",
  collecting: "Mọi người đang góp quỹ. Tới hạn chốt agent tự mua vé.",
  pre_trip: "Đã chốt tiền, chờ tới ngày đi.",
  traveling: "Đang đi: ai trả gì thì chụp bill ở tab Bill.",
  settling: "Đang tất toán: xem tab Tất toán.",
  closed: "Chuyến đã tất toán xong.",
};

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
  // Phiếu mức dự phòng hòa (03/12): các thẻ "bạn quyết" của cùng phiếu gom thành một việc, mỗi mức một nút.
  const bv = plan?.buffer_vote;
  const tieOf = (m: FeedItem) => {
    const c = m.card as {
      type?: string;
      intent?: string;
      proposal_id?: string;
      payload?: { vote_id?: string; option?: string };
    } | null;
    return c?.type === "proposal" &&
      c.intent === "rebalance" &&
      !!bv &&
      c.payload?.vote_id === bv.vote_id
      ? c
      : null;
  };
  const ties = feed.filter((m) => m.open && tieOf(m));
  const waiting = feed.filter((m) => m.open && m.card && !tieOf(m));
  const count = waiting.length + (ties.length > 0 ? 1 : 0);

  return (
    <div className="space-y-4 text-sm">
      <section>
        <p className="text-[11px] font-semibold uppercase tracking-wide text-neutral-500">
          Việc cần bạn làm{count > 0 && ` (${count})`}
        </p>
        {count === 0 && (
          <p className="mt-2 flex items-center gap-2 rounded-2xl bg-white p-3 text-xs text-neutral-600 shadow-sm ring-1 ring-neutral-100">
            <Icon name="circle-check" className="h-5 w-5 text-emerald-600" />
            Không có việc nào cần bạn xử lý lúc này.
          </p>
        )}
        <div className="mt-2 space-y-2">
          {ties.length > 0 && bv && (
            <article className="rounded-2xl bg-white p-3 shadow-sm ring-1 ring-amber-200">
              <div className="flex items-start gap-2.5">
                <span className="grid h-9 w-9 shrink-0 place-items-center rounded-xl bg-amber-50 text-amber-700">
                  <Icon name="shield" className="h-5 w-5" />
                </span>
                <div className="min-w-0 flex-1">
                  <p className="text-sm font-semibold leading-snug">
                    Chọn mức dự phòng
                  </p>
                  <p className="mt-0.5 text-xs text-neutral-600">
                    Nhóm bầu hòa phiếu nên bạn quyết. Chọn một mức, sau đó bấm
                    lập quỹ là mọi người bắt đầu góp.
                  </p>
                </div>
              </div>
              <div className="mt-2 space-y-1.5">
                {ties.map((m) => {
                  const c = tieOf(m)!;
                  const o = bv.options.find((x) => x.key === c.payload?.option);
                  const each = o?.label.match(/góp ([\d.]+đ\/tháng)/)?.[1];
                  return (
                    <button
                      key={m.id}
                      className="flex w-full items-center justify-between gap-2 rounded-xl border border-neutral-200 px-3 py-2 text-left text-xs hover:border-brand-400 hover:bg-brand-50"
                      onClick={() =>
                        act(
                          () => funds.confirm(sandbox, as, c.proposal_id!),
                          `Đã chọn dự phòng ${o?.pct ?? ""}%`,
                        )
                      }
                    >
                      <span className="font-semibold">
                        Dự phòng {o?.pct ?? "?"}%
                      </span>
                      <span className="text-neutral-600">
                        {each ? `mỗi người ${each}` : ""} · {o?.count ?? 0}{" "}
                        phiếu
                      </span>
                    </button>
                  );
                })}
              </div>
            </article>
          )}
          {waiting.map((m) => {
            const t = taskOf(m);
            return (
              <article
                key={m.id}
                className="rounded-2xl bg-white p-3 shadow-sm ring-1 ring-amber-200"
              >
                <div className="flex items-start gap-2.5">
                  <span className="grid h-9 w-9 shrink-0 place-items-center rounded-xl bg-amber-50 text-amber-700">
                    <Icon name={t.icon} className="h-5 w-5" />
                  </span>
                  <div className="min-w-0 flex-1">
                    <p className="text-sm font-semibold leading-snug">
                      {t.title}
                    </p>
                    <p className="mt-0.5 line-clamp-2 text-xs text-neutral-600">
                      {t.detail}
                    </p>
                  </div>
                </div>
                <FeedCard
                  card={m.card!}
                  sandbox={sandbox}
                  as={as}
                  proposalStatus={m.proposal_status}
                />
              </article>
            );
          })}
        </div>
      </section>

      <OwnerFundPanel fund={fund} sandbox={sandbox} as={as} plan={plan} />

      {plan && (
        <section className="rounded-xl border border-neutral-200 p-3">
          <p className="font-medium">
            Chuyến đi · {phaseLabel[plan.phase] ?? plan.phase}
          </p>
          <p className="text-xs text-neutral-500">
            {plan.phase === "planning" && fund.status === "draft"
              ? plan.vote?.status === "open"
                ? "Nhóm đang bầu kế hoạch."
                : plan.buffer_vote?.status === "open"
                  ? "Kế hoạch đã qua, nhóm đang chọn mức dự phòng."
                  : plan.buffer_vote?.status === "owner_decides"
                    ? "Mức dự phòng hòa phiếu: bạn chọn một mức ở trên."
                    : "Chờ bạn xác nhận lập quỹ."
              : (phaseHint[plan.phase] ?? "")}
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
