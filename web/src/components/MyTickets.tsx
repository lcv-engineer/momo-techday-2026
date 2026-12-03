"use client";

import { useEffect, useState } from "react";

import { Icon } from "@/components/Icon";
import { dateVn, funds, MyTicket, Sandbox } from "@/lib/api";

const kindIcon: Record<string, string> = {
  flight: "plane",
  train: "train",
  bus: "bus",
  stay: "map",
  ticket: "ticket",
};

const kindLabel: Record<string, string> = {
  flight: "Vé máy bay",
  train: "Vé tàu",
  bus: "Vé xe khách",
  stay: "Đặt phòng",
  ticket: "Vé vào cổng",
};

/**
 * Vé của tôi (quyết định 03/12): mỗi món quỹ đã mua có một vé riêng cho người đang xem: mã đặt chỗ, ghế / phòng, ngày
 * dùng, mã QR. Mọi mã là GIẢ LẬP. Vé có sự cố hiện tiến độ khiếu nại; đã hoàn tiền thì vé bị gạch.
 */
export function MyTickets({
  sandbox,
  as,
  fundId,
}: {
  sandbox: Sandbox;
  as: string;
  fundId: string;
}) {
  const [list, setList] = useState<MyTicket[] | null>(null);
  useEffect(() => {
    let live = true;
    const load = () =>
      funds.tickets(sandbox, as, fundId).then(
        (r) => live && setList(r.tickets),
        () => live && setList([]),
      );
    load();
    const t = setInterval(load, 5000);
    return () => {
      live = false;
      clearInterval(t);
    };
  }, [sandbox, as, fundId]);

  if (list === null)
    return <p className="text-xs text-neutral-500">Đang tải vé…</p>;
  if (list.length === 0)
    return (
      <p className="rounded-xl bg-neutral-50 p-3 text-xs text-neutral-600">
        Chưa có vé. Quỹ đủ tiền thì chủ quỹ xác nhận &ldquo;Mua tất cả
        vé&rdquo;, agent mua và gửi vé riêng cho từng người vào đây.
      </p>
    );
  return (
    <div className="space-y-3">
      {list.map((t) => {
        const refunded = t.status === "refunded";
        return (
          <article
            key={t.id}
            className={`overflow-hidden rounded-2xl bg-white shadow-sm ring-1 ring-neutral-100 ${refunded ? "opacity-60" : ""}`}
          >
            <header className="flex items-center gap-2 bg-brand-700 px-3 py-2 text-white">
              <Icon name={kindIcon[t.kind] ?? "ticket"} className="h-4 w-4" />
              <span className="text-[11px] font-semibold uppercase tracking-wide">
                {kindLabel[t.kind] ?? "Vé"}
              </span>
              <span
                className={`ml-auto rounded-full px-2 py-0.5 text-[10px] font-semibold ${refunded ? "bg-white/20" : "bg-emerald-400 text-emerald-950"}`}
              >
                {refunded ? "Đã hoàn tiền" : "Hợp lệ"}
              </span>
            </header>
            <div className="flex gap-3 p-3">
              <div className="min-w-0 flex-1 text-xs">
                <p
                  className={`text-sm font-semibold leading-snug ${refunded ? "line-through" : ""}`}
                >
                  {t.title}
                </p>
                <dl className="mt-2 grid grid-cols-[auto_1fr] gap-x-3 gap-y-1">
                  <dt className="text-neutral-500">Mã đặt chỗ</dt>
                  <dd className="font-mono font-semibold tracking-wider">
                    {t.booking_code}
                  </dd>
                  {t.seat && (
                    <>
                      <dt className="text-neutral-500">Chỗ</dt>
                      <dd className="font-semibold">{t.seat}</dd>
                    </>
                  )}
                  {t.valid_on && (
                    <>
                      <dt className="text-neutral-500">Ngày dùng</dt>
                      <dd className="font-semibold">
                        {dateVn(t.valid_on)}
                        {t.kind !== "stay" && t.kind !== "ticket" && (
                          <span className="font-normal text-neutral-600">
                            {" "}
                            ·{" "}
                            {new Date(t.valid_on).toLocaleTimeString("vi-VN", {
                              hour: "2-digit",
                              minute: "2-digit",
                              timeZone: "Asia/Ho_Chi_Minh",
                            })}
                          </span>
                        )}
                      </dd>
                    </>
                  )}
                </dl>
                {t.complaint && (
                  <p
                    className={`mt-2 inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-semibold ${t.complaint.status === "refunded" ? "bg-emerald-50 text-emerald-800" : "bg-amber-50 text-amber-800"}`}
                  >
                    <Icon name="receipt" className="h-3.5 w-3.5" />
                    {t.complaint.status === "refunded"
                      ? `Đã hoàn tiền về quỹ · ${t.complaint.code}`
                      : `Đang khiếu nại · ${t.complaint.code}`}
                  </p>
                )}
              </div>
              <Qr code={`${t.booking_code}-${t.id.slice(0, 8)}`} />
            </div>
          </article>
        );
      })}
      <p className="text-[11px] text-neutral-500">
        Vé, mã đặt chỗ và mã QR là giả lập cho demo.
      </p>
    </div>
  );
}

/** Ô QR giả lập: lưới 21×21 suy ra từ mã (ổn định), ba ô định vị ở góc như QR thật. Không quét được. */
function Qr({ code }: { code: string }) {
  const n = 21;
  let h = 2166136261;
  const bits: boolean[] = [];
  for (let i = 0; i < n * n; i++) {
    h ^= code.charCodeAt(i % code.length) + i;
    h = Math.imul(h, 16777619) >>> 0;
    bits.push((h & 1) === 1);
  }
  const finder = (x: number, y: number) =>
    [
      [0, 0],
      [n - 7, 0],
      [0, n - 7],
    ].some(([fx, fy]) => x >= fx && x < fx + 7 && y >= fy && y < fy + 7);
  const finderOn = (x: number, y: number) => {
    for (const [fx, fy] of [
      [0, 0],
      [n - 7, 0],
      [0, n - 7],
    ]) {
      const dx = x - fx;
      const dy = y - fy;
      if (dx >= 0 && dx < 7 && dy >= 0 && dy < 7) {
        const edge = dx === 0 || dx === 6 || dy === 0 || dy === 6;
        const core = dx >= 2 && dx <= 4 && dy >= 2 && dy <= 4;
        return edge || core;
      }
    }
    return false;
  };
  return (
    <svg
      viewBox={`0 0 ${n} ${n}`}
      className="h-20 w-20 shrink-0 rounded-md bg-white p-1 ring-1 ring-neutral-200"
      role="img"
      aria-label="Mã QR (giả lập)"
      shapeRendering="crispEdges"
    >
      {bits.map((on, i) => {
        const x = i % n;
        const y = Math.floor(i / n);
        const fill = finder(x, y) ? finderOn(x, y) : on;
        return fill ? (
          <rect key={i} x={x} y={y} width="1" height="1" fill="#171717" />
        ) : null;
      })}
    </svg>
  );
}
