"use client";

import { useCallback, useEffect, useState } from "react";

import { Phone } from "@/components/Phone";
import { api, ApiError, Me, Sandbox, vnd } from "@/lib/api";

const STORAGE_KEY = "thuquy.sandbox";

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
  const [members, setMembers] = useState<Me[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => setSandbox(loadSandbox()), []);

  const refresh = useCallback(async () => {
    if (!sandbox) return;
    try {
      setMembers(await Promise.all(sandbox.users.map((u) => api.me(sandbox, u.id))));
      setError(null);
    } catch (e) {
      if (e instanceof ApiError && e.status === 401) {
        saveSandbox(null);
        setSandbox(null);
      } else {
        setError("Không kết nối được máy chủ.");
      }
    }
  }, [sandbox]);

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
        <h1 className="text-2xl font-semibold">Thủ quỹ AI</h1>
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
              Giờ sandbox: {members[0] ? new Date(members[0].now_sim).toLocaleString("vi-VN") : "…"}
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
                setMembers([]);
              }}
            >
              Phiên mới
            </button>
          </div>
          {error && <p className="mb-4 rounded-lg bg-rose-50 p-2 text-sm text-rose-700">{error}</p>}
          <div className="flex flex-wrap justify-center gap-6">
            {members.map((m) => (
              <Phone key={m.user_id} title="Thành viên" subtitle={m.name}>
                <p className="text-sm text-neutral-500">Số dư</p>
                <p className="text-xl font-semibold">{vnd(m.balance)}</p>
              </Phone>
            ))}
          </div>
        </>
      )}
    </main>
  );
}
