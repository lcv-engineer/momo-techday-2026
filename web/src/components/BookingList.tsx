"use client";

import { useState } from "react";

import { Icon } from "@/components/Icon";
import { Fund, funds, Sandbox, TripPlan, vnd } from "@/lib/api";
import { ActionNote, useAction } from "@/lib/useAction";

/** Thứ tự nhóm theo BL §7.5: chỗ ở → đi lại → vui chơi. */
const groups: [string, string][] = [
  ["stay", "Chỗ ở"],
  ["transport", "Đi lại"],
  ["activity", "Vé tham quan"],
];

/**
 * "Cần đặt" (BL §7.5 UC6, quyết định 02/12): các món đặt được trong ví của kế hoạch đã thông qua.
 * Chủ quỹ tick nhiều món rồi mua một lần bằng tiền quỹ, không biểu quyết từng món; người khác chỉ xem trạng thái.
 */
export function BookingList({
  plan,
  fund,
  sandbox,
  as,
}: {
  plan: TripPlan;
  fund: Fund;
  sandbox: Sandbox;
  as: string;
}) {
  const a = useAction();
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const owner = fund.my_role === "owner";
  const canBuy = owner && ["collecting", "spending"].includes(fund.status);
  const items = plan.items.filter(
    (i) => i.bookable && i.status !== "cancelled",
  );
  if (items.length === 0) return null;

  const total = items
    .filter((i) => picked.has(i.id))
    .reduce((s, i) => s + i.est_amount, 0);
  const short = total > fund.balance;
  const toggle = (id: string) =>
    setPicked((p) => {
      const n = new Set(p);
      if (n.has(id)) n.delete(id);
      else n.add(id);
      return n;
    });
  const buy = () =>
    a.run(async () => {
      await funds.purchaseBatch(sandbox, as, plan.fund_id, [...picked]);
      setPicked(new Set());
    }, "Đã mua. Vé nằm trong quỹ để cả nhóm xem.");

  return (
    <section className="rounded-2xl bg-white p-3 shadow-sm ring-1 ring-neutral-100">
      <div className="flex items-center justify-between gap-2">
        <p className="flex items-center gap-1.5 font-semibold">
          <Icon name="ticket" className="h-4 w-4 text-brand-600" />
          Cần đặt
        </p>
        <span className="text-[11px] text-neutral-500">
          Quỹ đang có {vnd(fund.balance)}
        </span>
      </div>
      {groups.map(([cat, label]) => {
        const rows = items.filter((i) => i.category === cat);
        if (rows.length === 0) return null;
        return (
          <div key={cat} className="mt-2">
            <p className="text-[11px] font-medium uppercase tracking-wide text-neutral-400">
              {label}
            </p>
            <ul className="mt-1 divide-y divide-neutral-100">
              {rows.map((i) => {
                const bought = i.status === "purchased";
                return (
                  <li key={i.id}>
                    <label
                      className={`flex items-center gap-2 py-1.5 text-xs ${canBuy && !bought ? "cursor-pointer" : ""}`}
                    >
                      {bought ? (
                        <Icon
                          name="circle-check"
                          className="h-4 w-4 shrink-0 text-emerald-600"
                        />
                      ) : canBuy ? (
                        <input
                          type="checkbox"
                          className="h-4 w-4 shrink-0 accent-brand-600"
                          checked={picked.has(i.id)}
                          onChange={() => toggle(i.id)}
                        />
                      ) : (
                        <Icon
                          name="clock"
                          className="h-4 w-4 shrink-0 text-neutral-400"
                        />
                      )}
                      <span
                        className={`flex-1 ${bought ? "text-neutral-500" : ""}`}
                      >
                        {i.name}
                        {bought && (
                          <span className="ml-1 rounded bg-emerald-100 px-1 text-[10px] text-emerald-800">
                            đã mua
                          </span>
                        )}
                      </span>
                      <span className="tabular-nums">{vnd(i.est_amount)}</span>
                    </label>
                  </li>
                );
              })}
            </ul>
          </div>
        );
      })}
      {canBuy ? (
        <div className="mt-3 border-t border-neutral-200 pt-2">
          <div className="flex items-center justify-between text-xs">
            <span>Đã chọn {picked.size} món</span>
            <span className="font-semibold tabular-nums">{vnd(total)}</span>
          </div>
          {short && (
            <p className="mt-1 text-[11px] text-rose-700">
              Quỹ còn thiếu {vnd(total - fund.balance)} cho các món đã chọn.
            </p>
          )}
          <button
            className="btn-primary mt-2 w-full"
            disabled={a.busy || picked.size === 0 || short}
            onClick={buy}
          >
            Mua bằng tiền quỹ
          </button>
          <p className="mt-1 text-[11px] text-neutral-500">
            Kế hoạch đã được nhóm thông qua nên chủ quỹ đặt không cần biểu quyết
            từng món. Giá giả lập.
          </p>
          <ActionNote message={a.message} />
        </div>
      ) : (
        <p className="mt-2 text-[11px] text-neutral-500">
          {owner
            ? "Mua được khi quỹ đã lập."
            : "Chủ quỹ là người đặt vé cho cả nhóm."}
        </p>
      )}
    </section>
  );
}
