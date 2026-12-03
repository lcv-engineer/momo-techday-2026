"use client";

import { Icon } from "@/components/Icon";
import { NeedTime } from "@/components/NeedTime";
import { QrCode } from "@/components/QrCode";
import { dateVn, Fund, funds, Sandbox, TripPlan, vnd } from "@/lib/api";
import { fundWait } from "@/lib/fundWait";
import { ActionNote, useAction } from "@/lib/useAction";

const statusLabel: Record<string, string> = {
  unpaid: "chưa góp",
  partial: "còn thiếu",
  in_progress: "đang hoàn thành phần góp",
  paid: "đã đủ",
  over: "góp dư",
};

/** Màn Quỹ (TS §8): tiến độ không nêu tên người chưa đóng. Phần chủ quỹ thấy thêm nằm ở `OwnerFundPanel`. */
export function FundView({
  fund,
  sandbox,
  as,
  plan,
}: {
  fund: Fund;
  sandbox: Sandbox;
  as: string;
  /** Kế hoạch chuyến (nếu là quỹ chuyến): để nói vì sao quỹ chưa lập. */
  plan?: TripPlan | null;
}) {
  const { run: act, message } = useAction();
  const wait = fundWait(fund, plan);
  const next = fund.mine?.next_installment ?? null;
  const pct =
    fund.target > 0
      ? Math.min(100, Math.round((fund.collected / fund.target) * 100))
      : 0;
  const payUrl =
    fund.mine && typeof window !== "undefined"
      ? `${window.location.origin}/pay/${fund.mine.pay_code}`
      : "";

  if (wait)
    return (
      <div className="space-y-2 text-sm">
        <p className="font-medium">{fund.title}</p>
        <div className="rounded-xl bg-sky-50 p-3">
          <p className="flex items-center gap-1.5 text-xs font-medium text-sky-800">
            <Icon name="info" className="h-4 w-4 shrink-0" />
            Chưa lập quỹ nên chưa ai phải góp
          </p>
          <p className="mt-1 text-sm text-neutral-700">{wait}</p>
        </div>
      </div>
    );
  return (
    <div className="space-y-4 text-sm">
      <div>
        <p className="font-medium">{fund.title}</p>
        <div className="mt-2 h-2 overflow-hidden rounded-full bg-neutral-200">
          <div className="h-full bg-emerald-500" style={{ width: `${pct}%` }} />
        </div>
        <p className="mt-1 text-xs text-neutral-500">
          Đã góp {vnd(fund.collected)} / {vnd(fund.target)} · số dư quỹ{" "}
          {vnd(fund.balance)}
          {fund.cash_held > 0 &&
            ` · tiền mặt chủ quỹ giữ ${vnd(fund.cash_held)}`}
        </p>
      </div>

      {fund.mine && (
        <div className="rounded-xl border border-neutral-200 p-3">
          <p className="text-xs text-neutral-500">Phần của bạn</p>
          <p className="text-lg font-semibold">
            {vnd(Math.max(0, fund.mine.amount_due - fund.mine.paid))}{" "}
            <span className="text-xs font-normal text-neutral-500">
              {statusLabel[fund.mine.status]}
            </span>
          </p>
          {fund.mine.credit > 0 && (
            <p className="text-xs text-emerald-700">
              Tín dụng {vnd(fund.mine.credit)}
            </p>
          )}
          {fund.mine.arrangement === "deferred" && (
            <p className="text-xs text-neutral-600">Đã lùi hạn</p>
          )}
          {fund.mine.installments && (
            <ul className="mt-1 text-xs text-neutral-600">
              {fund.mine.installments.map((p, i) => (
                <li key={p.due_at_sim}>
                  Đợt {i + 1}: {vnd(p.amount)}, hạn {dateVn(p.due_at_sim)}
                </li>
              ))}
            </ul>
          )}
          {fund.mine.amount_due > fund.mine.paid && (
            <div className="mt-2 flex items-center gap-3">
              <QrCode value={payUrl} size={112} />
              <div className="space-y-2">
                <button
                  className="btn-primary"
                  onClick={() =>
                    act(
                      () =>
                        funds.pay(
                          sandbox,
                          as,
                          fund.mine!.obligation_id,
                          next?.amount,
                        ),
                      "Đã góp từ ví",
                    )
                  }
                >
                  {next ? `Góp đợt này ${vnd(next.amount)}` : "Góp 1 chạm"}
                </button>
                {!fund.mine.arrangement && (
                  <NeedTime
                    sandbox={sandbox}
                    as={as}
                    obligationId={fund.mine.obligation_id}
                  />
                )}
                <p className="break-all text-[11px] text-neutral-500">
                  Mã góp: {fund.mine.pay_code}
                </p>
              </div>
            </div>
          )}
        </div>
      )}

      <div>
        <p className="text-xs text-neutral-500">Đã đủ ({fund.paid.length})</p>
        <p>{fund.paid.join(", ") || "Chưa có ai"}</p>
        {fund.in_progress.length > 0 && (
          <p className="mt-1 text-xs text-neutral-500">
            {fund.in_progress.length} người đang hoàn thành phần góp
          </p>
        )}
      </div>

      {fund.cash_pending.length > 0 && (
        <div>
          <p className="text-xs text-neutral-500">
            Tiền mặt chờ xác nhận (chưa tính)
          </p>
          {fund.cash_pending.map((c) => (
            <p key={c.payment_id}>
              {c.name}: {vnd(c.amount)}
            </p>
          ))}
        </div>
      )}

      <ActionNote message={message} />
    </div>
  );
}

/** Phần chỉ chủ quỹ thấy (BL §6.3): ai chưa góp đủ, khoản chuyển khoản chưa rõ của ai. Hiện ở tab Quản lý. */
export function OwnerFundPanel({
  fund,
  sandbox,
  as,
  plan,
}: {
  fund: Fund;
  sandbox: Sandbox;
  as: string;
  plan?: TripPlan | null;
}) {
  const { run: act, message } = useAction();
  const wait = fundWait(fund, plan);
  if (wait)
    return (
      <div className="rounded-xl bg-sky-50 p-3">
        <p className="text-xs font-medium text-sky-800">Chưa lập quỹ</p>
        <p className="mt-1 text-sm text-neutral-700">{wait}</p>
      </div>
    );
  if (!fund.unpaid) return null;
  return (
    <>
      <div className="rounded-xl bg-amber-50 p-3">
        <p className="text-xs font-medium text-amber-800">
          Tiến độ góp (chỉ chủ quỹ thấy)
        </p>
        {/* 02/12: tiêu đề "Chưa góp đủ" từng hiện cả khi danh sách trống, đọc thành hai câu ngược nhau. */}
        {fund.unpaid.length > 0 ? (
          <p className="mt-1 text-xs text-neutral-600">
            Chưa góp đủ ({fund.unpaid.length} người)
          </p>
        ) : (
          <p className="mt-1 flex items-center gap-1.5 text-sm text-emerald-800">
            <Icon name="circle-check" className="h-4 w-4 shrink-0" />
            {fund.in_progress.length > 0
              ? "Không ai còn nợ"
              : "Mọi người đã góp đủ"}
          </p>
        )}
        {fund.in_progress.length > 0 && (
          <p className="mt-1 text-xs text-neutral-600">
            Đang hoàn thành phần góp (chia đợt / lùi hạn):{" "}
            {fund.in_progress.join(", ")}
          </p>
        )}
        {fund.unpaid.map((u) => (
          <div
            key={u.obligation_id}
            className="flex items-center justify-between gap-2"
          >
            <span>
              {u.name}: còn {vnd(u.remaining)}
            </span>
            <button
              className="text-xs text-brand-700 underline"
              onClick={() => {
                const users = sandbox.users;
                const who = users.find((x) => x.name === u.name);
                if (who)
                  act(
                    () =>
                      funds.recordCash(
                        sandbox,
                        as,
                        fund.id,
                        who.id,
                        u.remaining,
                      ),
                    `Đã ghi tiền mặt, chờ ${u.name} xác nhận`,
                  );
              }}
            >
              Ghi tiền mặt
            </button>
          </div>
        ))}
        {fund.unclear && fund.unclear.length > 0 && (
          <>
            <p className="mt-3 text-xs text-neutral-600">
              Khoản chưa rõ của ai, hoặc agent đã khớp (gán lại nếu sai)
            </p>
            {fund.unclear.map((p) => (
              <div key={p.payment_id} className="mt-1">
                <p>
                  {vnd(p.amount)} · {p.payer_name || "không tên"} · “{p.memo}”
                </p>
                {p.ai_matched_to && (
                  <p className="text-xs text-sky-700">
                    Agent khớp cho {p.ai_matched_to}
                  </p>
                )}
                <select
                  className="input text-sm"
                  defaultValue=""
                  onChange={(e) =>
                    e.target.value &&
                    act(
                      () =>
                        funds.assign(sandbox, as, p.payment_id, e.target.value),
                      "Đã gán",
                    )
                  }
                >
                  <option value="">
                    {p.ai_matched_to ? "Gán lại cho…" : "Gán cho…"}
                  </option>
                  {fund.unpaid!.map((u) => (
                    <option key={u.obligation_id} value={u.obligation_id}>
                      {u.name}
                    </option>
                  ))}
                </select>
              </div>
            ))}
          </>
        )}
      </div>
      <ActionNote message={message} />
    </>
  );
}
