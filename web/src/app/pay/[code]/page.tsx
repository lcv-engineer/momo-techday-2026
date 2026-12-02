"use client";

import { use, useEffect, useState } from "react";

import { Turnstile } from "@/components/Turnstile";
import { pay, PayView, vnd } from "@/lib/api";

/** Trang góp mở từ QR trên điện thoại thật (TS §8). Mô phỏng chuyển khoản ngân hàng, không cần đăng nhập. */
export default function PayPage({ params }: { params: Promise<{ code: string }> }) {
  const { code } = use(params);
  const [view, setView] = useState<PayView | null>(null);
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [done, setDone] = useState(false);
  const [busy, setBusy] = useState(false);
  // Một khóa cho mỗi lần mở trang: bấm hai lần không bị trừ hai lần.
  const [key] = useState(() => crypto.randomUUID());
  const [token, setToken] = useState<string | null>(null);

  useEffect(() => {
    pay
      .show(code)
      .then(setView)
      .catch((e) => setError(e instanceof Error ? e.message : "Không mở được mã góp"));
  }, [code]);

  const submit = async () => {
    if (!view || view.remaining <= 0) return;
    setBusy(true);
    try {
      setView(await pay.submit(code, view.remaining, name, key, token));
      setDone(true);
    } catch (e) {
      setError(e instanceof Error ? e.message : "Không góp được");
    } finally {
      setBusy(false);
    }
  };

  return (
    <main className="mx-auto max-w-sm px-4 py-8 text-neutral-900">
      <div className="rounded-2xl bg-white p-5 shadow">
        <p className="text-xs uppercase tracking-wide text-neutral-500">Chuyển khoản mô phỏng</p>
        {error && <p className="mt-3 text-sm text-rose-700">{error}</p>}
        {view && (
          <>
            <h1 className="mt-1 text-lg font-semibold">{view.fund_title}</h1>
            <p className="text-sm text-neutral-600">Phần góp của {view.member}</p>
            <p className="mt-4 text-3xl font-semibold">{vnd(view.remaining)}</p>
            <p className="text-xs text-neutral-500">
              Phải góp {vnd(view.amount_due)} · đã góp {vnd(view.paid)}
            </p>
            {done ? (
              <p className="mt-4 rounded-lg bg-emerald-50 p-3 text-sm text-emerald-800">Đã nhận. Bảng của nhóm đã cập nhật.</p>
            ) : view.remaining > 0 ? (
              <>
                <input
                  className="input mt-4"
                  placeholder="Tên người chuyển (không bắt buộc)"
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  maxLength={100}
                />
                <Turnstile onToken={setToken} />
                <button className="btn-primary mt-3 w-full" disabled={busy} onClick={submit}>
                  Chuyển {vnd(view.remaining)}
                </button>
              </>
            ) : (
              <p className="mt-4 text-sm text-emerald-700">Phần này đã góp đủ.</p>
            )}
          </>
        )}
        <p className="mt-6 text-[11px] text-neutral-400">Ví mô phỏng, dữ liệu tổng hợp, không có tiền thật.</p>
      </div>
    </main>
  );
}
