"use client";

import { useState } from "react";

import { api, ApiError, Me, Precheck, Sandbox, speak, vnd } from "@/lib/api";
import { Phone } from "./Phone";

type Props = { sandbox: Sandbox; userId: string; me: Me | null; onChange: () => void };

export function SenderPhone({ sandbox, userId, me, onChange }: Props) {
  const [to, setTo] = useState("0912345678");
  const [amount, setAmount] = useState("20000000");
  const [memo, setMemo] = useState("Gửi mẹ tiền chợ");
  const [check, setCheck] = useState<Precheck | null>(null);
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<string | null>(null);

  const run = async (fn: () => Promise<void>) => {
    setBusy(true);
    setNote(null);
    try {
      await fn();
    } catch (e) {
      setNote(e instanceof ApiError ? e.message : "Có lỗi, thử lại nhé.");
    } finally {
      setBusy(false);
    }
  };

  const send = (precheckId?: string) =>
    run(async () => {
      await api.transfer(sandbox, userId, { to_account_number: to, amount: Number(amount), memo, precheck_id: precheckId });
      setCheck(null);
      setNote("Đã chuyển.");
      onChange();
    });

  const submit = () =>
    run(async () => {
      const pc = await api.precheck(sandbox, userId, to, Number(amount), memo);
      if (!pc.alert) {
        await api.transfer(sandbox, userId, { to_account_number: to, amount: Number(amount), memo, precheck_id: pc.precheck_id });
        setNote("Đã chuyển.");
        onChange();
        return;
      }
      setCheck(pc);
      if (pc.message) speak(pc.message);
    });

  const reportMistake = (txId: string) =>
    run(async () => {
      const c = await api.reportMistake(sandbox, userId, txId);
      setNote(`Đã gửi yêu cầu hoàn trả chính thức. Mã yêu cầu: ${c.verify_code}`);
      onChange();
    });

  return (
    <Phone title="Người chuyển" subtitle={me ? `${me.name} · ${vnd(me.balance)}` : "…"}>
      <div className="space-y-2">
        <label className="block text-xs text-neutral-500">
          Số tài khoản nhận
          <input className="input" value={to} onChange={(e) => setTo(e.target.value)} list="contacts" />
        </label>
        <datalist id="contacts">
          {me?.contacts.map((c) => (
            <option key={c.number} value={c.number}>
              {c.alias}
            </option>
          ))}
        </datalist>
        <label className="block text-xs text-neutral-500">
          Số tiền
          <input className="input" inputMode="numeric" value={amount} onChange={(e) => setAmount(e.target.value.replace(/\D/g, ""))} />
          <span className="text-neutral-400">{amount ? vnd(Number(amount)) : ""}</span>
        </label>
        <label className="block text-xs text-neutral-500">
          Lời nhắn
          <input className="input" value={memo} onChange={(e) => setMemo(e.target.value)} />
        </label>
        <button className="btn-primary w-full" disabled={busy || !amount} onClick={submit}>
          Chuyển
        </button>
      </div>

      {check && (
        <div role="alertdialog" className="mt-3 rounded-xl border border-amber-300 bg-amber-50 p-3 text-sm text-amber-950">
          <p className="font-medium">{check.message}</p>
          <div className="mt-3 flex gap-2">
            {check.suggested_amount ? (
              <button
                className="btn-primary flex-1"
                onClick={() => {
                  setAmount(String(check.suggested_amount));
                  setCheck(null);
                }}
              >
                Sửa thành {vnd(check.suggested_amount)}
              </button>
            ) : (
              <button className="btn-primary flex-1" onClick={() => setCheck(null)}>
                Sửa lại
              </button>
            )}
            <button className="btn-ghost flex-1" disabled={busy} onClick={() => send(check.precheck_id)}>
              Đúng rồi, chuyển
            </button>
          </div>
        </div>
      )}

      {note && <p className="mt-3 rounded-lg bg-neutral-100 p-2 text-xs text-neutral-700">{note}</p>}

      <h3 className="mt-4 text-xs font-semibold uppercase tracking-wide text-neutral-500">Giao dịch gần đây</h3>
      <ul className="mt-1 divide-y divide-neutral-100 text-sm">
        {me?.transactions.map((t) => (
          <li key={t.id} className="flex items-center justify-between gap-2 py-2">
            <div className="min-w-0">
              <p className="truncate">{t.outgoing ? `→ ${t.to}` : `← ${t.from}`}</p>
              <p className="text-xs text-neutral-400">{t.kind === "refund" ? "Hoàn tiền" : t.memo}</p>
            </div>
            <div className="text-right">
              <p className={t.outgoing ? "text-neutral-900" : "text-emerald-600"}>
                {t.outgoing ? "-" : "+"}
                {vnd(t.amount)}
              </p>
              {t.outgoing && t.kind === "transfer" && (
                <button className="text-xs text-rose-600 underline" disabled={busy} onClick={() => reportMistake(t.id)}>
                  Tôi chuyển nhầm
                </button>
              )}
            </div>
          </li>
        ))}
      </ul>
    </Phone>
  );
}
