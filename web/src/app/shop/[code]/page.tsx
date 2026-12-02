"use client";

import { use, useCallback, useEffect, useState } from "react";

import { Turnstile } from "@/components/Turnstile";
import { shop, ShopView, SwipeResult, vnd } from "@/lib/api";

const statusLabel: Record<string, string> = {
  paid: "đã trả",
  draft: "chờ duyệt",
  voting: "nhóm đang biểu quyết",
  cancelled: "đã hủy",
  rejected: "bị bác",
};

function resultText(r: SwipeResult): string {
  switch (r.status) {
    case "paid":
      return "Đã trả bằng tiền quỹ. Cả nhóm đã thấy giao dịch.";
    case "awaiting_approval":
      return "Vượt hạn mức hôm nay: chờ một thành viên khác duyệt trong 15 phút.";
    case "voting":
      return "Khoản lớn: cả nhóm đang biểu quyết.";
    case "existing":
      return `Khoản này đã gửi (${statusLabel[r.expense_status] ?? r.expense_status}).`;
  }
}

/** Điểm bán mô phỏng mở từ mã quẹt trên điện thoại thật (TS §8): trả bằng tiền quỹ, không cần đăng nhập. */
export default function ShopPage({ params }: { params: Promise<{ code: string }> }) {
  const { code } = use(params);
  const [view, setView] = useState<ShopView | null>(null);
  const [merchant, setMerchant] = useState("");
  const [amount, setAmount] = useState("");
  const [mine, setMine] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<SwipeResult | null>(null);
  const [busy, setBusy] = useState(false);
  // Một khóa cho mỗi lần bấm trả; đổi sau khi xong để lần quẹt sau là khoản mới.
  const [key, setKey] = useState(() => crypto.randomUUID());
  const [token, setToken] = useState<string | null>(null);

  const load = useCallback(
    () =>
      shop
        .show(code)
        .then((v) => {
          setView(v);
          setMerchant((m) => m || v.merchants[0]?.id || "");
        })
        .catch((e) => setError(e instanceof Error ? e.message : "Không mở được mã quẹt")),
    [code],
  );

  useEffect(() => {
    load();
  }, [load]);

  const submit = async () => {
    const n = Number(amount);
    if (!merchant || !Number.isInteger(n) || n < 1000) {
      setError("Nhập số tiền từ 1.000đ");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const v = await shop.submit(code, merchant, n, mine, key, token);
      setView(v);
      setResult(v.result ?? null);
      setAmount("");
      setKey(crypto.randomUUID());
      setToken(null);
    } catch (e) {
      setError(e instanceof Error ? e.message : "Không trả được");
    } finally {
      setBusy(false);
    }
  };

  return (
    <main className="mx-auto max-w-sm px-4 py-8 text-neutral-900">
      <div className="rounded-2xl bg-white p-5 shadow">
        <p className="text-xs uppercase tracking-wide text-neutral-500">Điểm bán mô phỏng · quẹt chung từ quỹ</p>
        {error && <p className="mt-3 text-sm text-rose-700">{error}</p>}
        {view && (
          <>
            <h1 className="mt-1 text-lg font-semibold">{view.fund_title}</h1>
            <p className="text-sm text-neutral-600">Người quẹt: {view.member}</p>
            <p className="mt-2 text-xs text-neutral-500">
              Hôm nay đã quẹt {vnd(view.used_today)} · còn {vnd(view.left_today)} trong hạn mức
            </p>
            {!view.active ? (
              <p className="mt-4 text-sm text-neutral-600">Chỉ quẹt được khi chuyến đang đi và Quỹ minh bạch bật.</p>
            ) : (
              <>
                <select className="input mt-4" value={merchant} onChange={(e) => setMerchant(e.target.value)} aria-label="Điểm bán">
                  {view.merchants.map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.name}
                    </option>
                  ))}
                </select>
                <input
                  className="input mt-2"
                  type="number"
                  min={1000}
                  inputMode="numeric"
                  placeholder="Số tiền"
                  value={amount}
                  onChange={(e) => setAmount(e.target.value)}
                  aria-label="Số tiền"
                />
                <div className="mt-2 flex gap-4 text-sm">
                  <label className="flex items-center gap-1">
                    <input type="radio" checked={!mine} onChange={() => setMine(false)} /> Chung cả nhóm
                  </label>
                  <label className="flex items-center gap-1">
                    <input type="radio" checked={mine} onChange={() => setMine(true)} /> Của riêng tôi
                  </label>
                </div>
                {/* key đổi sau mỗi lần trả: token Turnstile chỉ dùng một lần */}
                <Turnstile key={key} onToken={setToken} />
                <button className="btn-primary mt-3 w-full" disabled={busy} onClick={submit}>
                  Trả bằng tiền quỹ
                </button>
              </>
            )}
            {result && <p className="mt-4 rounded-lg bg-emerald-50 p-3 text-sm text-emerald-800">{resultText(result)}</p>}
            {view.recent.length > 0 && (
              <div className="mt-4">
                <div className="flex items-center justify-between">
                  <p className="text-xs text-neutral-500">Gần đây</p>
                  <button className="text-xs underline" onClick={load}>
                    Cập nhật
                  </button>
                </div>
                <ul className="mt-1 space-y-1 text-xs">
                  {view.recent.map((r) => (
                    <li key={r.expense_id} className="flex justify-between">
                      <span>
                        {r.merchant} · {vnd(r.amount)}
                      </span>
                      <span className="text-neutral-500">{statusLabel[r.status] ?? r.status}</span>
                    </li>
                  ))}
                </ul>
              </div>
            )}
          </>
        )}
        <p className="mt-6 text-[11px] text-neutral-400">Ví mô phỏng, dữ liệu tổng hợp, không có tiền thật.</p>
      </div>
    </main>
  );
}
