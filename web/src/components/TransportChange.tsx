"use client";

import { useState } from "react";

import { Icon } from "@/components/Icon";
import { AgentReply, funds, Sandbox, Trip, vnd } from "@/lib/api";

type Reply = Extract<AgentReply, { type: "transport_change" }>;

const hhmm = (m: number) =>
  `${String(Math.floor((m % 1440) / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
const hours = (min: number) =>
  min < 60
    ? `${min} phút`
    : `${(min / 60).toFixed(min % 60 ? 1 : 0).replace(".", ",")} giờ`;

/**
 * Nhắn đổi vé (quyết định 02/12): agent hỏi lại đổi sang loại nào, đưa lịch chuyến đi / về như trang bán vé.
 * Chọn xong bấm "Mở phiếu cho cả nhóm"; phiếu qua thì kế hoạch, lịch trình và mức góp đổi theo.
 */
export function TransportChange({
  reply,
  sandbox,
  as,
  onDone,
}: {
  reply: Reply;
  sandbox: Sandbox;
  as: string;
  onDone: (text: string) => void;
}) {
  const first = (reply.wanted ?? reply.kinds[0]?.kind) as Trip["kind"];
  // Mỗi chiều chọn loại riêng (03/12: đi và về không nhất thiết cùng phương tiện).
  const [outKind, setOutKind] = useState<Trip["kind"]>(first);
  const [backKind, setBackKind] = useState<Trip["kind"]>(first);
  const ko = reply.kinds.find((x) => x.kind === outKind) ?? reply.kinds[0];
  const kb = reply.kinds.find((x) => x.kind === backKind) ?? reply.kinds[0];
  const [out, setOut] = useState<string | null>(null);
  const [back, setBack] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const outTrip = ko?.out.find((t) => t.id === out);
  const backTrip = kb?.back.find((t) => t.id === back);

  const pickKind = (x: Trip["kind"]) => {
    setOutKind(x);
    setBackKind(x);
    setOut(null);
    setBack(null);
  };

  const submit = async () => {
    if (!outTrip || !backTrip) return;
    setBusy(true);
    setError(null);
    try {
      const r = await funds.planTransport(
        sandbox,
        as,
        reply.fund_id,
        outTrip.id,
        backTrip.id,
      );
      onDone(r.reply.type ? r.reply.text : "Đã mở phiếu cho cả nhóm.");
    } catch (e) {
      setError(e instanceof Error ? e.message : "Lỗi");
    } finally {
      setBusy(false);
    }
  };

  const row = (t: Trip, on: boolean, pick: () => void) => (
    <button
      key={t.id}
      className={`mt-1 flex w-full items-center gap-2 rounded-lg border px-2 py-1.5 text-left text-xs ${on ? "border-brand-400 bg-brand-50" : "border-neutral-200"}`}
      onClick={pick}
    >
      {on ? (
        <Icon name="circle-check" className="h-4 w-4 shrink-0 text-brand-600" />
      ) : (
        <span className="h-4 w-4 shrink-0 rounded-full border-2 border-neutral-300" />
      )}
      <span className="w-[92px] shrink-0 font-semibold tabular-nums">
        {hhmm(t.depart_min)} → {hhmm(t.depart_min + t.duration_min)}
        {t.depart_min + t.duration_min >= 1440 && (
          <sup className="font-normal text-neutral-500">+1</sup>
        )}
      </span>
      <span className="min-w-0 flex-1 truncate">
        {t.name}
        <span className="block text-[11px] text-neutral-500">
          {hours(t.duration_min)}
        </span>
      </span>
      <span className="shrink-0 tabular-nums">{vnd(t.price)}</span>
    </button>
  );

  if (!ko || !kb) return null;
  return (
    <div className="space-y-2 rounded-xl border border-neutral-200 bg-white p-3 text-sm">
      <div
        className={`grid gap-1 ${reply.kinds.length > 2 ? "grid-cols-3" : reply.kinds.length === 2 ? "grid-cols-2" : "grid-cols-1"}`}
      >
        {reply.kinds.map((x) => (
          <button
            key={x.kind}
            className={`rounded-lg border px-2 py-1.5 text-xs font-medium ${x.kind === outKind && x.kind === backKind ? "border-brand-400 bg-brand-50 text-brand-700" : "border-neutral-200"}`}
            onClick={() => pickKind(x.kind)}
          >
            {x.label}
          </button>
        ))}
      </div>
      {(
        [
          ["Chiều đi", ko.out, out, setOut, outKind, setOutKind],
          ["Chiều về", kb.back, back, setBack, backKind, setBackKind],
        ] as const
      ).map(([title, rows, value, set, kind, setDirKind]) => (
        <div key={title}>
          <div className="flex items-center justify-between gap-2">
            <p className="text-xs font-medium">{title}</p>
            {reply.kinds.length > 1 && (
              <div className="flex gap-1">
                {reply.kinds.map((x) => (
                  <button
                    key={x.kind}
                    className={`rounded-full border px-2 py-0.5 text-[10px] ${x.kind === kind ? "border-brand-400 bg-brand-50 font-semibold text-brand-700" : "border-neutral-200 text-neutral-600"}`}
                    onClick={() => {
                      setDirKind(x.kind);
                      set(null);
                    }}
                  >
                    {x.label}
                  </button>
                ))}
              </div>
            )}
          </div>
          <div className="max-h-48 overflow-y-auto">
            {rows.map((t) => row(t, value === t.id, () => set(t.id)))}
          </div>
        </div>
      ))}
      {outTrip && backTrip && (
        <p className="text-xs text-neutral-700">
          Vé mới: {vnd((outTrip.price + backTrip.price) * reply.people)} cho{" "}
          {reply.people} người (đi + về). Lịch trình xếp lại theo giờ tới, giờ
          về mới.
        </p>
      )}
      <button
        className="btn-primary w-full"
        disabled={!outTrip || !backTrip || busy}
        onClick={submit}
      >
        Mở phiếu cho cả nhóm
      </button>
      {error && <p className="text-xs text-rose-600">{error}</p>}
    </div>
  );
}
