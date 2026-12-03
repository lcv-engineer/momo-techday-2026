"use client";

import { useState } from "react";

import { Icon } from "@/components/Icon";
import { mapsUrl, SightThumb } from "@/components/SightMedia";
import { AgentReply, funds, Sandbox, vnd } from "@/lib/api";

type Reply = Extract<AgentReply, { type: "sight_change" }>;
type Sight = Reply["options"][number];

const hours = (min: number) =>
  min < 60
    ? `${min} phút`
    : `${(min / 60).toFixed(min % 60 ? 1 : 0).replace(".", ",")} giờ`;

/**
 * Đổi một điểm trong lịch trình (quyết định 03/12): chọn điểm cũ (nếu chưa rõ) và điểm mới (ảnh, giá vé, thời gian,
 * xem review), bấm "Mở phiếu cho cả nhóm". Phiếu qua thì lịch trình xếp lại với điểm mới, dự toán tính lại.
 */
export function SightChange({
  reply,
  sandbox,
  as,
  onDone,
  onCancel,
}: {
  reply: Reply;
  sandbox: Sandbox;
  as: string;
  onDone: (text: string) => void;
  onCancel?: () => void;
}) {
  const [from, setFrom] = useState<string | null>(reply.from_id);
  const [to, setTo] = useState<string | null>(reply.to_id);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const old = reply.stops.find((s) => s.id === from);
  const pick = reply.options.find((s) => s.id === to);

  const submit = async () => {
    if (!from || !to) return;
    setBusy(true);
    setError(null);
    try {
      const r = await funds.planSight(sandbox, as, reply.fund_id, from, to);
      onDone(r.reply.type ? r.reply.text : "Đã mở phiếu cho cả nhóm.");
    } catch (e) {
      setError(e instanceof Error ? e.message : "Lỗi");
    } finally {
      setBusy(false);
    }
  };

  const row = (s: Sight, on: boolean, choose: () => void) => (
    <li key={s.id}>
      <button
        className={`flex w-full items-center gap-2 rounded-lg border p-2 text-left text-xs ${on ? "border-brand-400 bg-brand-50" : "border-neutral-200"}`}
        onClick={choose}
      >
        <SightThumb media={s.media} name={s.name} />
        <span className="min-w-0 flex-1">
          <span className="block font-medium leading-snug">{s.name}</span>
          <span className="block text-[11px] text-neutral-500">
            {s.duration_min ? hours(s.duration_min) : ""}
            {s.area && ` · ${s.area}`}
          </span>
          <a
            href={mapsUrl(s.name, reply.destination)}
            target="_blank"
            rel="noreferrer"
            className="text-[11px] font-medium text-brand-700"
            onClick={(e) => e.stopPropagation()}
          >
            Xem review ›
          </a>
        </span>
        <span className="shrink-0 tabular-nums">
          {s.price > 0 ? vnd(s.price) : "Miễn phí"}
        </span>
        {on && (
          <Icon
            name="circle-check"
            className="h-4 w-4 shrink-0 text-brand-600"
          />
        )}
      </button>
    </li>
  );

  return (
    <div className="space-y-2 rounded-xl border border-neutral-200 bg-white p-3 text-sm">
      {!reply.from_id && (
        <div>
          <p className="text-xs font-medium">Điểm muốn bỏ</p>
          <ul className="mt-1 space-y-1">
            {reply.stops.map((s) =>
              row(s, from === s.id, () => setFrom(s.id)),
            )}
          </ul>
        </div>
      )}
      <div>
        <p className="text-xs font-medium">
          {old ? `Thay ${old.name} bằng` : "Điểm mới"}
          <span className="font-normal text-neutral-500">
            {" "}
            (giá vé mỗi người)
          </span>
        </p>
        <ul className="mt-1 max-h-72 space-y-1 overflow-y-auto">
          {reply.options.map((s) => row(s, to === s.id, () => setTo(s.id)))}
        </ul>
      </div>
      {old && pick && (
        <p className="text-xs text-neutral-700">
          {old.name} → {pick.name}. Lịch trình xếp lại theo giờ vé, dự toán tính
          lại khi phiếu qua.
        </p>
      )}
      <div className="flex gap-2">
        {onCancel && (
          <button className="btn-ghost" onClick={onCancel}>
            Thôi
          </button>
        )}
        <button
          className="btn-primary flex-1"
          disabled={!from || !to || busy}
          onClick={submit}
        >
          Mở phiếu cho cả nhóm
        </button>
      </div>
      {error && <p className="text-xs text-rose-600">{error}</p>}
    </div>
  );
}
