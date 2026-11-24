"use client";

import { useState } from "react";

import { api, ApiError, Me, Sandbox, vnd } from "@/lib/api";
import { Phone } from "./Phone";

type Props = { sandbox: Sandbox; userId: string; me: Me | null; onChange: () => void };

export function ReceiverPhone({ sandbox, userId, me, onChange }: Props) {
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  const [done, setDone] = useState<Set<string>>(new Set());

  const act = async (caseId: string, fn: () => Promise<unknown>, ok: string) => {
    setBusy(true);
    setNote(null);
    try {
      await fn();
      setDone((s) => new Set(s).add(caseId));
      setNote(ok);
      onChange();
    } catch (e) {
      setNote(e instanceof ApiError ? e.message : "Có lỗi, thử lại nhé.");
    } finally {
      setBusy(false);
    }
  };

  return (
    <Phone title="Người nhận" subtitle={me ? `${me.name} · ${vnd(me.balance)}` : "…"}>
      <p className="rounded-lg bg-sky-50 p-2 text-xs text-sky-900">
        Giữ nguyên số tiền, đừng chuyển đi đâu. Chỉ trả bằng nút trong ứng dụng.
      </p>
      {note && <p className="mt-2 rounded-lg bg-neutral-100 p-2 text-xs text-neutral-700">{note}</p>}

      <h3 className="mt-4 text-xs font-semibold uppercase tracking-wide text-neutral-500">Hộp thư</h3>
      <ul className="mt-1 space-y-2 text-sm">
        {me?.inbox.length === 0 && <li className="text-neutral-400">Chưa có tin nào.</li>}
        {me?.inbox.map((m) => (
          <li key={m.id} className="rounded-xl border border-neutral-200 p-3">
            {m.case_id && (
              <span className="mb-1 inline-block rounded-full bg-emerald-100 px-2 py-0.5 text-[11px] font-medium text-emerald-800">
                Yêu cầu hoàn trả trong ứng dụng
              </span>
            )}
            <p>{m.text}</p>
            {m.case_id && !done.has(m.case_id) && (
              <div className="mt-2 flex gap-2">
                <button
                  className="btn-primary flex-1"
                  disabled={busy}
                  onClick={() => act(m.case_id!, () => api.acceptRefund(sandbox, userId, m.case_id!), "Đã hoàn tiền về đúng người gửi.")}
                >
                  Hoàn tiền
                </button>
                <button
                  className="btn-ghost flex-1"
                  disabled={busy}
                  onClick={() => {
                    const reason = window.prompt("Lý do từ chối?");
                    if (reason) act(m.case_id!, () => api.declineRefund(sandbox, userId, m.case_id!, reason), "Đã gửi lý do từ chối.");
                  }}
                >
                  Từ chối
                </button>
              </div>
            )}
          </li>
        ))}
      </ul>

      <h3 className="mt-4 text-xs font-semibold uppercase tracking-wide text-neutral-500">Giao dịch</h3>
      <ul className="mt-1 divide-y divide-neutral-100 text-sm">
        {me?.transactions.map((t) => (
          <li key={t.id} className="flex justify-between py-2">
            <span className="truncate">{t.outgoing ? `→ ${t.to}` : `← ${t.from}`}</span>
            <span className={t.outgoing ? "" : "text-emerald-600"}>
              {t.outgoing ? "-" : "+"}
              {vnd(t.amount)}
            </span>
          </li>
        ))}
      </ul>
    </Phone>
  );
}
