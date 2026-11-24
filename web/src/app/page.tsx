"use client";

import { useCallback, useEffect, useState } from "react";

import { ReceiverPhone } from "@/components/ReceiverPhone";
import { SenderPhone } from "@/components/SenderPhone";
import { api, ApiError, Me, Sandbox } from "@/lib/api";

const STORAGE_KEY = "chuyennham.sandbox";

function loadSandbox(): Sandbox | null {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    return raw ? (JSON.parse(raw) as Sandbox) : null;
  } catch {
    return null;
  }
}

function saveSandbox(sb: Sandbox | null) {
  try {
    if (sb) window.localStorage.setItem(STORAGE_KEY, JSON.stringify(sb));
    else window.localStorage.removeItem(STORAGE_KEY);
  } catch {
    /* trình duyệt chặn storage: bỏ qua, phiên chỉ mất khi tải lại trang */
  }
}

export default function Home() {
  const [sandbox, setSandbox] = useState<Sandbox | null>(null);
  const [sender, setSender] = useState<Me | null>(null);
  const [receiver, setReceiver] = useState<Me | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const senderId = sandbox?.users.find((u) => u.role === "sender")?.id;
  const receiverId = sandbox?.users.find((u) => u.role === "receiver")?.id;

  useEffect(() => setSandbox(loadSandbox()), []);

  const refresh = useCallback(async () => {
    if (!sandbox || !senderId || !receiverId) return;
    try {
      const [s, r] = await Promise.all([api.me(sandbox, senderId), api.me(sandbox, receiverId)]);
      setSender(s);
      setReceiver(r);
      setError(null);
    } catch (e) {
      if (e instanceof ApiError && e.status === 401) {
        saveSandbox(null);
        setSandbox(null);
      } else {
        setError("Không kết nối được máy chủ.");
      }
    }
  }, [sandbox, senderId, receiverId]);

  useEffect(() => {
    refresh();
    const t = setInterval(refresh, 4000);
    return () => clearInterval(t);
  }, [refresh]);

  const start = async () => {
    setBusy(true);
    try {
      const sb = await api.createSandbox();
      saveSandbox(sb);
      setSandbox(sb);
    } catch {
      setError("Không tạo được phiên demo.");
    } finally {
      setBusy(false);
    }
  };

  const advance = async (hours: number) => {
    if (!sandbox) return;
    await api.advanceClock(sandbox, hours);
    // Worker quét mỗi 5 giây; làm mới sau một nhịp.
    setTimeout(refresh, 5500);
    refresh();
  };

  return (
    <main className="mx-auto max-w-6xl px-4 py-8">
      <header className="mb-6">
        <h1 className="text-2xl font-semibold">Agent chuyển nhầm tiền</h1>
        <p className="text-sm text-neutral-500">
          Ví mô phỏng, dữ liệu tổng hợp. Mỗi phiên demo là một sandbox riêng.
        </p>
      </header>

      {!sandbox ? (
        <button className="btn-primary" disabled={busy} onClick={start}>
          Bắt đầu demo
        </button>
      ) : (
        <>
          <div className="mb-4 flex flex-wrap items-center gap-2 text-sm">
            <span className="text-neutral-500">
              Giờ sandbox: {sender ? new Date(sender.now_sim).toLocaleString("vi-VN") : "…"}
            </span>
            <button className="btn-ghost" onClick={() => advance(24)}>
              Tua +24h
            </button>
            <button className="btn-ghost" onClick={() => advance(72)}>
              Tua +3 ngày
            </button>
            <button
              className="btn-ghost"
              onClick={() => {
                saveSandbox(null);
                setSandbox(null);
                setSender(null);
                setReceiver(null);
              }}
            >
              Phiên mới
            </button>
          </div>
          {error && <p className="mb-4 rounded-lg bg-rose-50 p-2 text-sm text-rose-700">{error}</p>}
          <div className="flex flex-col items-center gap-6 md:flex-row md:items-start md:justify-center">
            {senderId && <SenderPhone sandbox={sandbox} userId={senderId} me={sender} onChange={refresh} />}
            {receiverId && <ReceiverPhone sandbox={sandbox} userId={receiverId} me={receiver} onChange={refresh} />}
          </div>
        </>
      )}
    </main>
  );
}
