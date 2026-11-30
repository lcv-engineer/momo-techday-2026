"use client";

import { useCallback, useEffect, useState } from "react";

import { dateVn, Report, Sandbox, Settlement, settlement, vnd, Wrapped } from "@/lib/api";
import { ActionNote, useAction } from "@/lib/useAction";

const POLL_MS = 1500;

const sourceLabel: Record<string, string> = { wallet: "Ví", bank_qr: "QR ngân hàng", cash: "Tiền mặt", bnpl_sim: "Ví Trả Sau" };

/** Tab Tất toán (BL §6.7, §7.7, §7.8): bảng của mình, OK / Sai chỗ này; chủ quỹ gửi lại bảng, tất toán; báo cáo và Wrapped. */
export function SettleView({ sandbox, as, fundId, closed }: { sandbox: Sandbox; as: string; fundId: string; closed: boolean }) {
  const [s, setS] = useState<Settlement | null>(null);
  const [report, setReport] = useState<Report | null>(null);
  const [wrapped, setWrapped] = useState<Wrapped | null>(null);
  const [note, setNote] = useState("");
  const [disputing, setDisputing] = useState(false);
  const { run, busy, message } = useAction();

  const refresh = useCallback(async () => {
    try {
      setS(await settlement.get(sandbox, as, fundId));
      if (closed) {
        const [r, w] = await Promise.all([settlement.report(sandbox, as, fundId), settlement.wrapped(sandbox, as, fundId)]);
        setReport(r);
        setWrapped(w);
      }
    } catch {
      /* giữ dữ liệu cũ */
    }
  }, [sandbox, as, fundId, closed]);

  useEffect(() => {
    refresh();
    const t = setInterval(refresh, POLL_MS);
    return () => clearInterval(t);
  }, [refresh]);

  if (!s) return <p className="text-sm text-neutral-500">Đang tải…</p>;
  const m = s.mine;

  return (
    <div className="space-y-4 text-sm">
      {m && (
        <div className="rounded-lg border border-neutral-200 p-3">
          <p className="font-medium">Bảng của bạn</p>
          <dl className="mt-1 grid grid-cols-2 gap-y-1 text-xs">
            <dt className="text-neutral-500">Góp vào quỹ</dt>
            <dd className="text-right">{vnd(m.paid_in)}</dd>
            <dt className="text-neutral-500">Tiền túi ứng trả hộ</dt>
            <dd className="text-right">{vnd(m.advanced)}</dd>
            <dt className="text-neutral-500">Đã tiêu (phần của bạn)</dt>
            <dd className="text-right">{vnd(m.spent)}</dd>
            <dt className="font-medium">Số dư</dt>
            <dd className={`text-right font-medium ${m.balance < 0 ? "text-rose-700" : "text-emerald-700"}`}>
              {m.balance > 0 ? `được hoàn ${vnd(m.balance)}` : m.balance < 0 ? `còn thiếu ${vnd(-m.balance)}` : vnd(0)}
            </dd>
          </dl>
        </div>
      )}

      {s.status === "confirming" && (
        <div className="space-y-2">
          <p className="text-xs text-neutral-500">
            {s.confirmed}/{s.members} người đã bấm OK
            {s.until_sim && <> · hạn {dateVn(s.until_sim)}, hết hạn mà không ai báo sai thì coi như đồng ý</>}
          </p>
          {s.my_confirm && (
            <p className="text-xs">Bạn đã chọn: {s.my_confirm.status === "ok" ? "OK" : `Sai chỗ này (${s.my_confirm.note ?? ""})`}</p>
          )}
          <div className="flex gap-2">
            <button className="btn-primary" disabled={busy} onClick={() => run(() => settlement.confirm(sandbox, as, fundId, "ok"), "Đã xác nhận OK")}>
              OK
            </button>
            <button className="btn-ghost" disabled={busy} onClick={() => setDisputing((d) => !d)}>
              Sai chỗ này
            </button>
          </div>
          {disputing && (
            <div className="flex gap-2">
              <input
                className="input flex-1"
                placeholder="Khoản nào sai?"
                maxLength={500}
                value={note}
                onChange={(e) => setNote(e.target.value)}
              />
              <button
                className="btn-ghost"
                disabled={busy || !note.trim()}
                onClick={() =>
                  run(async () => {
                    await settlement.confirm(sandbox, as, fundId, "dispute", note);
                    setDisputing(false);
                  }, "Đã báo chủ quỹ")
                }
              >
                Gửi
              </button>
            </div>
          )}

          {s.is_owner && (
            <div className="space-y-2 rounded-lg bg-neutral-50 p-3">
              <p className="text-xs text-neutral-500">
                Quỹ còn {vnd(s.fund_balance)}
                {!!s.cash_held && <> · bạn đang giữ {vnd(s.cash_held)} tiền mặt</>}
              </p>
              {s.disputes?.map((d, i) => (
                <p key={i} className="text-xs text-rose-700">
                  {d.name} báo sai: {d.note}
                </p>
              ))}
              {!!s.unassigned && <p className="text-xs text-rose-700">Còn {vnd(s.unassigned)} trong quỹ chưa gán người góp (tab Quỹ).</p>}
              {!!s.open_bills?.length && <p className="text-xs text-rose-700">Còn {s.open_bills.length} bill chưa chia xong (tab Bill).</p>}
              <div className="flex gap-2">
                <button
                  className="btn-primary"
                  disabled={busy || !s.can_settle}
                  onClick={() =>
                    run(async () => {
                      const r = await settlement.settle(sandbox, as, fundId);
                      if (r.result === "waiting") throw new Error(`Đang đợi ${r.owing.length} người góp phần thiếu, đã nhắn riêng`);
                    }, "Đã tất toán")
                  }
                >
                  Tất toán
                </button>
                <button className="btn-ghost" disabled={busy} onClick={() => run(() => settlement.resend(sandbox, as, fundId), "Đã gửi lại bảng")}>
                  Gửi lại bảng
                </button>
              </div>
            </div>
          )}
        </div>
      )}
      <ActionNote message={message} />

      {wrapped && (
        <div className="rounded-xl bg-neutral-900 p-4 text-white">
          <p className="text-xs uppercase tracking-wide text-neutral-400">Trip Wrapped</p>
          <p className="mt-1 text-base font-semibold">{wrapped.destination ?? wrapped.title}</p>
          <ul className="mt-2 space-y-1 text-xs">
            {wrapped.lines.map((l) => (
              <li key={l}>{l}</li>
            ))}
          </ul>
        </div>
      )}

      {report && (
        <div className="space-y-3">
          <p>{report.summary}</p>
          <div>
            <p className="font-medium">Thu</p>
            {report.income.map((i) => (
              <p key={i.source} className="flex justify-between text-xs">
                <span>{sourceLabel[i.source] ?? i.source}</span>
                <span>{vnd(i.amount)}</span>
              </p>
            ))}
          </div>
          <div>
            <p className="font-medium">Dự toán so với thực chi</p>
            {report.by_category.map((c) => (
              <p key={c.category} className="flex justify-between text-xs">
                <span>{c.category}</span>
                <span>
                  {c.budget != null ? `${vnd(c.budget)} → ` : ""}
                  {vnd(c.actual)}
                </span>
              </p>
            ))}
          </div>
          <div>
            <p className="font-medium">Khoản chi</p>
            {report.expenses.map((e) => (
              <p key={e.id} className="flex justify-between text-xs">
                <span>
                  {e.merchant || e.category}
                  {e.advanced_by && <> · {e.advanced_by} ứng</>}
                  {!e.has_receipt && e.no_receipt_reason && <> · không hóa đơn: {e.no_receipt_reason}</>}
                </span>
                <span>{vnd(e.amount)}</span>
              </p>
            ))}
          </div>
          <div>
            <p className="font-medium">Số dư từng người</p>
            {report.balances.map((b) => (
              <p key={b.user_id} className="flex justify-between text-xs">
                <span>
                  {b.name}: góp {vnd(b.contributed)}, tiêu {vnd(b.spent)}
                </span>
                <span>{vnd(b.balance)}</span>
              </p>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
