"use client";

import { useCallback, useEffect, useState } from "react";

import { QrCode } from "@/components/QrCode";
import { Sandbox, swipe, SwipeInfo, vnd } from "@/lib/api";
import { ActionNote, useAction } from "@/lib/useAction";

const POLL_MS = 1500;

/** Tab Đang đi (BL §7.6): ngân sách sống hôm nay, mã quẹt chung từ quỹ của mình; chủ quỹ bật quẹt cho từng người. */
export function TravelView({ sandbox, as, fundId }: { sandbox: Sandbox; as: string; fundId: string }) {
  const [info, setInfo] = useState<SwipeInfo | null>(null);
  const { busy, message, run } = useAction();

  const refresh = useCallback(async () => {
    try {
      setInfo(await swipe.get(sandbox, as, fundId));
    } catch {
      /* mất kết nối: giữ dữ liệu cũ */
    }
  }, [sandbox, as, fundId]);

  useEffect(() => {
    refresh();
    const t = setInterval(refresh, POLL_MS);
    return () => clearInterval(t);
  }, [refresh]);

  if (!info) return <p className="text-sm text-neutral-500">Đang tải…</p>;
  const me = info.me;
  const shopUrl = me.code && typeof window !== "undefined" ? `${window.location.origin}/shop/${me.code}` : "";

  const toggle = (userId: string, enabled: boolean, raw: string) => {
    const limit = raw.trim() === "" ? null : Number(raw);
    return run(async () => {
      await swipe.set(sandbox, as, fundId, userId, enabled, limit);
      await refresh();
    }, enabled ? "Đã bật quẹt chung" : "Đã tắt quẹt chung");
  };

  return (
    <div className="space-y-4 text-sm">
      <div className="rounded-xl bg-emerald-50 p-3">
        <p className="text-xs text-emerald-800">Ngân sách sống hôm nay</p>
        {info.allowance ? (
          <>
            <p className="text-2xl font-semibold text-emerald-900">{vnd(info.allowance.per_person)}/người</p>
            <p className="text-xs text-emerald-800">
              Dự toán ăn chơi còn {vnd(info.allowance.remaining)} cho {info.allowance.days_left} ngày
            </p>
          </>
        ) : (
          <p className="text-xs text-emerald-800">Có khi chuyến đi bắt đầu.</p>
        )}
      </div>

      <div className="rounded-xl border border-neutral-200 p-3">
        <p className="text-xs text-neutral-500">Quẹt chung từ quỹ</p>
        {me.enabled && me.code ? (
          <div className="mt-2 flex items-center gap-3">
            <QrCode value={shopUrl} size={112} />
            <div className="space-y-1 text-xs text-neutral-600">
              <p>Quét mã này ở quầy để trả bằng tiền quỹ (điểm bán giả lập).</p>
              {me.limit_today !== null && (
                <p>
                  Hôm nay đã quẹt {vnd(me.used_today)} / hạn mức {vnd(me.limit_today)}
                </p>
              )}
              <p className="break-all text-[11px] text-neutral-500">Mã quẹt: {me.code}</p>
            </div>
          </div>
        ) : (
          <p className="mt-1 text-xs text-neutral-600">Chủ quỹ chưa bật quẹt chung cho bạn.</p>
        )}
      </div>

      {info.members && (
        <div className="rounded-xl border border-neutral-200 p-3">
          <p className="text-xs text-neutral-500">
            Chủ quỹ: bật quẹt cho từng người. Bỏ trống hạn mức = bằng ngân sách sống.
            {!info.transparent && " Quỹ chưa bật Quỹ minh bạch nên chưa bật được."}
          </p>
          <ul className="mt-2 space-y-2">
            {info.members.map((m) => (
              <li key={m.user_id}>
                <form
                  className="flex items-center gap-2"
                  onSubmit={(e) => {
                    e.preventDefault();
                    const raw = String(new FormData(e.currentTarget).get("limit") ?? "");
                    toggle(m.user_id, !m.enabled, raw);
                  }}
                >
                  <span className="w-14 truncate">{m.name}</span>
                  <input
                    name="limit"
                    type="number"
                    min={1}
                    className="input mt-0 w-28 text-xs"
                    placeholder="Hạn mức/ngày"
                    defaultValue={m.daily_limit ?? ""}
                    aria-label={`Hạn mức mỗi ngày của ${m.name}`}
                    disabled={m.enabled}
                  />
                  <button className={m.enabled ? "btn-ghost" : "btn-primary"} disabled={busy}>
                    {m.enabled ? "Tắt" : "Bật"}
                  </button>
                </form>
              </li>
            ))}
          </ul>
        </div>
      )}
      <ActionNote message={message} />
    </div>
  );
}
