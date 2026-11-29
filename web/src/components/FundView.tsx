"use client";

import { useState } from "react";

import { QrCode } from "@/components/QrCode";
import { Fund, funds, Sandbox, vnd } from "@/lib/api";

const statusLabel: Record<string, string> = {
  unpaid: "chưa góp",
  partial: "còn thiếu",
  in_progress: "đang hoàn thành phần góp",
  paid: "đã đủ",
  over: "góp dư",
};

/** Màn Quỹ (TS §8): tiến độ không nêu tên người chưa đóng; chủ quỹ thấy thêm ai chưa đóng và hộp "chưa rõ". */
export function FundView({ fund, sandbox, as }: { fund: Fund; sandbox: Sandbox; as: string }) {
  const [msg, setMsg] = useState<string | null>(null);
  const pct = fund.target > 0 ? Math.min(100, Math.round((fund.collected / fund.target) * 100)) : 0;
  const act = async (fn: () => Promise<unknown>, done: string) => {
    try {
      await fn();
      setMsg(done);
    } catch (e) {
      setMsg(e instanceof Error ? e.message : "Lỗi");
    }
  };
  const payUrl = fund.mine && typeof window !== "undefined" ? `${window.location.origin}/pay/${fund.mine.pay_code}` : "";

  return (
    <div className="space-y-4 text-sm">
      <div>
        <p className="font-medium">{fund.title}</p>
        <div className="mt-2 h-2 overflow-hidden rounded-full bg-neutral-200">
          <div className="h-full bg-emerald-500" style={{ width: `${pct}%` }} />
        </div>
        <p className="mt-1 text-xs text-neutral-500">
          Đã góp {vnd(fund.collected)} / {vnd(fund.target)} · số dư quỹ {vnd(fund.balance)}
          {fund.cash_held > 0 && ` · tiền mặt chủ quỹ giữ ${vnd(fund.cash_held)}`}
        </p>
      </div>

      {fund.mine && (
        <div className="rounded-xl border border-neutral-200 p-3">
          <p className="text-xs text-neutral-500">Phần của bạn</p>
          <p className="text-lg font-semibold">
            {vnd(Math.max(0, fund.mine.amount_due - fund.mine.paid))}{" "}
            <span className="text-xs font-normal text-neutral-500">{statusLabel[fund.mine.status]}</span>
          </p>
          {fund.mine.credit > 0 && <p className="text-xs text-emerald-700">Tín dụng {vnd(fund.mine.credit)}</p>}
          {fund.mine.amount_due > fund.mine.paid && (
            <div className="mt-2 flex items-center gap-3">
              <QrCode value={payUrl} size={112} />
              <div className="space-y-2">
                <button className="btn-primary" onClick={() => act(() => funds.pay(sandbox, as, fund.mine!.obligation_id), "Đã góp từ ví")}>
                  Góp 1 chạm
                </button>
                <p className="break-all text-[11px] text-neutral-500">Mã góp: {fund.mine.pay_code}</p>
              </div>
            </div>
          )}
        </div>
      )}

      <div>
        <p className="text-xs text-neutral-500">Đã đủ ({fund.paid.length})</p>
        <p>{fund.paid.join(", ") || "Chưa có ai"}</p>
        {fund.in_progress.length > 0 && (
          <p className="mt-1 text-xs text-neutral-500">{fund.in_progress.length} người đang hoàn thành phần góp</p>
        )}
      </div>

      {fund.cash_pending.length > 0 && (
        <div>
          <p className="text-xs text-neutral-500">Tiền mặt chờ xác nhận (chưa tính)</p>
          {fund.cash_pending.map((c) => (
            <p key={c.payment_id}>
              {c.name}: {vnd(c.amount)}
            </p>
          ))}
        </div>
      )}

      {fund.unpaid && (
        <div className="rounded-xl bg-amber-50 p-3">
          <p className="text-xs font-medium text-amber-800">Chỉ chủ quỹ thấy</p>
          <p className="mt-1 text-xs text-neutral-600">Chưa góp đủ</p>
          {fund.unpaid.length === 0 && <p>Mọi người đã góp đủ</p>}
          {fund.unpaid.map((u) => (
            <div key={u.obligation_id} className="flex items-center justify-between gap-2">
              <span>
                {u.name}: còn {vnd(u.remaining)}
              </span>
              <button
                className="text-xs text-rose-700 underline"
                onClick={() => {
                  const users = sandbox.users;
                  const who = users.find((x) => x.name === u.name);
                  if (who) act(() => funds.recordCash(sandbox, as, fund.id, who.id, u.remaining), `Đã ghi tiền mặt, chờ ${u.name} xác nhận`);
                }}
              >
                Ghi tiền mặt
              </button>
            </div>
          ))}
          {fund.unclear && fund.unclear.length > 0 && (
            <>
              <p className="mt-3 text-xs text-neutral-600">Khoản chưa rõ của ai</p>
              {fund.unclear.map((p) => (
                <div key={p.payment_id} className="mt-1">
                  <p>
                    {vnd(p.amount)} · {p.payer_name || "không tên"} · “{p.memo}”
                  </p>
                  <select
                    className="input text-sm"
                    defaultValue=""
                    onChange={(e) => e.target.value && act(() => funds.assign(sandbox, as, p.payment_id, e.target.value), "Đã gán")}
                  >
                    <option value="">Gán cho…</option>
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
      )}
      {msg && <p className="text-xs text-neutral-600">{msg}</p>}
    </div>
  );
}
