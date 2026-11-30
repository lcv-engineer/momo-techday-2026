"use client";

import { useState } from "react";

/** Nút gọi API: chống bấm hai lần khi đang chạy, giữ câu báo thành công hoặc lỗi để hiện dưới nút. */
export function useAction() {
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<{ ok: boolean; text: string } | null>(null);
  const run = async (fn: () => Promise<unknown>, done: string) => {
    setBusy(true);
    try {
      await fn();
      setMessage({ ok: true, text: done });
    } catch (e) {
      setMessage({ ok: false, text: e instanceof Error ? e.message : "Lỗi" });
    } finally {
      setBusy(false);
    }
  };
  return { busy, message, run };
}

/** Câu báo của `useAction`, xanh khi thành công, đỏ khi lỗi. */
export function ActionNote({ message }: { message: { ok: boolean; text: string } | null }) {
  if (!message) return null;
  return <p className={`mt-2 text-xs ${message.ok ? "text-emerald-700" : "text-rose-700"}`}>{message.text}</p>;
}
