"use client";

import { useCallback, useEffect, useState } from "react";

import { Icon } from "@/components/Icon";
import { QrCode } from "@/components/QrCode";
import {
  dateVn,
  funds,
  Report,
  Sandbox,
  Settlement,
  settlement,
  vnd,
  Wrapped,
} from "@/lib/api";
import { ActionNote, useAction } from "@/lib/useAction";

const POLL_MS = 1500;

const sourceLabel: Record<string, string> = {
  wallet: "Ví",
  bank_qr: "QR ngân hàng",
  cash: "Tiền mặt",
  bnpl_sim: "Ví Trả Sau",
};

/** Vẽ thẻ Wrapped ra PNG bằng canvas phía trình duyệt (TS §8), rồi tải về. */
function downloadWrapped(w: Wrapped) {
  const width = 1080;
  const pad = 80;
  const ctx = document.createElement("canvas").getContext("2d")!;
  // Ngắt dòng theo bề rộng trước để biết chiều cao ảnh.
  ctx.font = "40px system-ui, sans-serif";
  const lines = w.lines.flatMap((text) => {
    const out: string[] = [];
    let cur = "";
    for (const word of text.split(" ")) {
      const next = cur ? `${cur} ${word}` : word;
      if (ctx.measureText(next).width > width - 2 * pad && cur) {
        out.push(cur);
        cur = word;
      } else cur = next;
    }
    return [...out, cur, ""];
  });
  const canvas = ctx.canvas;
  canvas.width = width;
  canvas.height = pad * 2 + 200 + lines.length * 56;
  const c = canvas.getContext("2d")!;
  c.fillStyle = "#171717";
  c.fillRect(0, 0, canvas.width, canvas.height);
  c.fillStyle = "#a3a3a3";
  c.font = "600 32px system-ui, sans-serif";
  c.fillText("TRIP WRAPPED", pad, pad + 32);
  c.fillStyle = "#ffffff";
  c.font = "700 72px system-ui, sans-serif";
  c.fillText(w.destination ?? w.title, pad, pad + 130);
  c.font = "40px system-ui, sans-serif";
  lines.forEach((l, i) => c.fillText(l, pad, pad + 230 + i * 56));
  c.fillStyle = "#737373";
  c.font = "28px system-ui, sans-serif";
  c.fillText("Ví mô phỏng, dữ liệu tổng hợp", pad, canvas.height - pad / 2);
  const a = document.createElement("a");
  a.download = "trip-wrapped.png";
  a.href = canvas.toDataURL("image/png");
  a.click();
}

/** Tab Tất toán (BL §6.7, §7.7, §7.8): bảng của mình, OK / Sai chỗ này; chủ quỹ gửi lại bảng, tất toán; báo cáo và Wrapped. */
export function SettleView({
  sandbox,
  as,
  fundId,
  closed,
  onNextTrip,
}: {
  sandbox: Sandbox;
  as: string;
  fundId: string;
  closed: boolean;
  onNextTrip?: (fromFundId: string) => void;
}) {
  const [s, setS] = useState<Settlement | null>(null);
  const [report, setReport] = useState<Report | null>(null);
  const [wrapped, setWrapped] = useState<Wrapped | null>(null);
  const [note, setNote] = useState("");
  const [disputing, setDisputing] = useState(false);
  const { run, busy, message } = useAction();

  const refresh = useCallback(async () => {
    try {
      setS(await settlement.get(sandbox, as, fundId));
      if (closed) {
        const [r, w] = await Promise.all([
          settlement.report(sandbox, as, fundId),
          settlement.wrapped(sandbox, as, fundId),
        ]);
        setReport(r);
        setWrapped(w);
      }
    } catch {
      /* giữ dữ liệu cũ */
    }
  }, [sandbox, as, fundId, closed]);

  useEffect(() => {
    refresh();
    const t = setInterval(refresh, POLL_MS);
    return () => clearInterval(t);
  }, [refresh]);

  if (!s) return <p className="text-sm text-neutral-500">Đang tải…</p>;
  const m = s.mine;

  return (
    <div className="space-y-4 text-sm">
      {/* Trạng thái: tạm tính giữa chuyến / đang xác nhận / đã tất toán (03/12). */}
      <p className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wide text-brand-700">
        <Icon name="scale" className="h-4 w-4" />
        {s.preview
          ? "Tạm tính giữa chuyến"
          : s.status === "confirming"
            ? "Đang tất toán"
            : s.status === "closed"
              ? "Đã tất toán"
              : "Tất toán"}
      </p>
      {m && (
        <div
          className={`rounded-2xl p-4 shadow-sm ${m.balance < 0 ? "bg-rose-600 text-white" : m.balance > 0 ? "bg-emerald-600 text-white" : "bg-white ring-1 ring-neutral-100"}`}
        >
          <p className="text-xs opacity-90">
            {m.balance > 0
              ? s.status === "closed"
                ? "Quỹ đã hoàn cho bạn"
                : "Bạn sẽ nhận lại từ quỹ"
              : m.balance < 0
                ? "Bạn cần góp thêm vào quỹ"
                : "Bạn đã cân bằng với quỹ"}
          </p>
          <p className="mt-0.5 text-3xl font-bold tabular-nums">
            {vnd(Math.abs(m.balance))}
          </p>
          <p className="mt-1 text-xs opacity-90">
            {m.balance > 0
              ? s.status === "closed"
                ? "Tiền đã về ví MoMo của bạn."
                : s.status === "confirming"
                  ? "Tự hoàn về ví khi mọi người xác nhận và người thiếu góp bù xong."
                  : "Hoàn về ví khi kết thúc chuyến và mọi người xác nhận bảng."
              : m.balance < 0
                ? "Bạn đã tiêu nhiều hơn phần đã góp. Góp ngay để quỹ đủ trả các khoản tiếp theo."
                : "Bạn không nợ quỹ, quỹ không nợ bạn."}
          </p>
          {m.balance < 0 && s.status !== "closed" && (
            <div className="mt-3 space-y-2">
              {s.my_top_up ? (
                <div className="flex items-center gap-3 rounded-xl bg-white p-2.5 text-neutral-900">
                  <QrCode
                    value={`${typeof window !== "undefined" ? window.location.origin : ""}/pay/${s.my_top_up.pay_code}`}
                    size={96}
                  />
                  <div className="min-w-0 text-xs">
                    <p className="font-semibold">Quét QR để chuyển khoản</p>
                    <p className="mt-0.5">
                      Số tiền:{" "}
                      <span className="font-semibold tabular-nums">
                        {vnd(s.my_top_up.remaining)}
                      </span>
                    </p>
                    <p className="mt-0.5 text-neutral-600">
                      Mã góp:{" "}
                      <span className="font-mono font-semibold">
                        {s.my_top_up.pay_code}
                      </span>
                    </p>
                  </div>
                </div>
              ) : (
                <button
                  className="w-full rounded-xl bg-white/15 py-2 text-xs font-semibold text-white ring-1 ring-white/40 disabled:opacity-60"
                  disabled={busy}
                  onClick={() =>
                    run(async () => {
                      await settlement.topUp(sandbox, as, fundId);
                      await refresh();
                    }, "Đã tạo mã QR góp thêm")
                  }
                >
                  Hiện mã QR chuyển khoản
                </button>
              )}
              <button
                className="w-full rounded-xl bg-white py-2.5 text-sm font-semibold text-rose-700 disabled:opacity-60"
                disabled={busy}
                onClick={() =>
                  run(
                    async () => {
                      const r =
                        s.my_top_up ??
                        (await settlement.topUp(sandbox, as, fundId));
                      await funds.pay(sandbox, as, r.obligation_id);
                      await refresh();
                    },
                    `Đã góp thêm ${vnd(-m.balance)} từ ví`,
                  )
                }
              >
                Góp {vnd(s.my_top_up?.remaining ?? -m.balance)} từ ví MoMo
              </button>
            </div>
          )}
        </div>
      )}
      {(s.pending_bill_ids?.length ?? 0) > 0 && (
        <p className="flex items-start gap-2 rounded-xl bg-amber-50 p-2.5 text-xs text-amber-900">
          <Icon name="clock" className="mt-0.5 h-4 w-4 shrink-0" />
          <span>
            {s.pending_bill_ids!.length} bill đang chờ mọi người xác nhận nên
            chưa tính vào số dư (xác nhận ở tab Bill hoặc tin nhắn). Chốt hết
            mới tất toán được.
          </span>
        </p>
      )}
      {m && (
        <div className="rounded-2xl bg-white p-3 text-xs shadow-sm ring-1 ring-neutral-100">
          <p className="mb-1.5 text-[11px] font-semibold uppercase tracking-wide text-neutral-500">
            Vì sao
          </p>
          <dl className="grid grid-cols-[1fr_auto] gap-y-1.5">
            <dt className="text-neutral-600">Bạn góp vào quỹ</dt>
            <dd className="text-right font-medium tabular-nums">
              {vnd(m.paid_in)}
            </dd>
            {m.advanced > 0 && (
              <>
                <dt className="text-neutral-600">
                  + Bạn trả hộ nhóm (tiền túi)
                </dt>
                <dd className="text-right font-medium tabular-nums">
                  {vnd(m.advanced)}
                </dd>
              </>
            )}
            <dt className="text-neutral-600">− Phần bạn đã tiêu (theo bill)</dt>
            <dd className="text-right font-medium tabular-nums">
              {vnd(m.spent)}
            </dd>
            <dt className="border-t border-neutral-100 pt-1.5 font-semibold">
              = Số dư
            </dt>
            <dd
              className={`border-t border-neutral-100 pt-1.5 text-right font-semibold tabular-nums ${m.balance < 0 ? "text-rose-700" : "text-emerald-700"}`}
            >
              {m.balance > 0 ? "+" : m.balance < 0 ? "−" : ""}
              {vnd(Math.abs(m.balance))}
            </dd>
          </dl>
          {s.preview && (
            <p className="mt-2 text-[11px] text-neutral-500">
              Tạm tính theo các bill đã gửi tới lúc này; gửi thêm bill thì số dư
              đổi theo.
            </p>
          )}
        </div>
      )}
      {s.is_owner && s.rows && s.rows.length > 0 && (
        <div className="rounded-2xl bg-white p-3 text-xs shadow-sm ring-1 ring-neutral-100">
          <p className="mb-1.5 text-[11px] font-semibold uppercase tracking-wide text-neutral-500">
            Cả nhóm (chỉ chủ quỹ thấy) · quỹ còn {vnd(s.fund_balance)}
          </p>
          <ul className="divide-y divide-neutral-100">
            {s.rows.map((r) => (
              <li key={r.user_id} className="flex items-center gap-2 py-1.5">
                <span className="grid h-7 w-7 shrink-0 place-items-center rounded-full bg-neutral-100 text-[11px] font-semibold">
                  {r.name.charAt(0)}
                </span>
                <span className="flex-1">{r.name}</span>
                <span
                  className={`rounded-full px-2 py-0.5 text-[11px] font-semibold tabular-nums ${r.balance < 0 ? "bg-rose-50 text-rose-700" : r.balance > 0 ? "bg-emerald-50 text-emerald-700" : "bg-neutral-100 text-neutral-600"}`}
                >
                  {r.balance > 0
                    ? `Nhận lại ${vnd(r.balance)}`
                    : r.balance < 0
                      ? `Góp thêm ${vnd(-r.balance)}`
                      : "Cân bằng"}
                </span>
              </li>
            ))}
          </ul>
          {s.preview && (
            <p className="mt-2 text-[11px] text-neutral-500">
              Kết thúc chuyến ở tab Quản lý để gửi bảng cho mọi người xác nhận
              và hoàn tiền.
            </p>
          )}
        </div>
      )}

      {s.status === "confirming" &&
        m &&
        (m.balance > 0 ||
          s.carry.can_defer ||
          s.carry.my_choice === "defer") && (
          <div className="rounded-lg bg-sky-50 p-3 text-xs">
            <p className="font-medium">Tiền sang chuyến sau</p>
            {m.balance > 0 ? (
              <>
                <p className="mt-1">
                  {s.carry.my_choice === "keep"
                    ? "Bạn đang giữ phần dư cho chuyến sau."
                    : "Mặc định phần dư hoàn về ví khi tất toán."}
                </p>
                <button
                  className="btn-ghost mt-1"
                  disabled={busy}
                  onClick={() =>
                    run(
                      () =>
                        settlement.carry(
                          sandbox,
                          as,
                          fundId,
                          s.carry.my_choice === "keep" ? null : "keep",
                        ),
                      s.carry.my_choice === "keep"
                        ? "Sẽ hoàn về ví"
                        : "Đã giữ cho chuyến sau",
                    )
                  }
                >
                  {s.carry.my_choice === "keep"
                    ? "Hoàn về ví"
                    : "Giữ cho chuyến sau"}
                </button>
              </>
            ) : (
              <>
                <p className="mt-1">
                  {s.carry.my_choice === "defer"
                    ? "Phần thiếu của bạn sẽ cộng vào kỳ góp đầu của chuyến sau."
                    : "Tiền nhóm giữ cho chuyến sau đủ bù phần thiếu của bạn: có thể trừ vào chuyến sau thay vì góp ngay."}
                </p>
                <button
                  className="btn-ghost mt-1"
                  disabled={busy}
                  onClick={() =>
                    run(
                      () =>
                        settlement.carry(
                          sandbox,
                          as,
                          fundId,
                          s.carry.my_choice === "defer" ? null : "defer",
                        ),
                      s.carry.my_choice === "defer"
                        ? "Sẽ góp ngay khi tất toán"
                        : "Đã chọn trừ vào chuyến sau",
                    )
                  }
                >
                  {s.carry.my_choice === "defer"
                    ? "Góp ngay thay vì trừ"
                    : "Trừ vào chuyến sau"}
                </button>
              </>
            )}
          </div>
        )}

      {s.status === "confirming" && (
        <div className="space-y-2">
          <p className="text-xs text-neutral-500">
            {s.confirmed}/{s.members} người đã bấm OK
            {s.until_sim && (
              <>
                {" "}
                · hạn {dateVn(s.until_sim)}, hết hạn mà không ai báo sai thì coi
                như đồng ý
              </>
            )}
          </p>
          {s.my_confirm && (
            <p className="text-xs">
              Bạn đã chọn:{" "}
              {s.my_confirm.status === "ok"
                ? "OK"
                : `Sai chỗ này (${s.my_confirm.note ?? ""})`}
            </p>
          )}
          <div className="flex gap-2">
            <button
              className="btn-primary"
              disabled={busy}
              onClick={() =>
                run(
                  () => settlement.confirm(sandbox, as, fundId, "ok"),
                  "Đã xác nhận OK",
                )
              }
            >
              OK
            </button>
            <button
              className="btn-ghost"
              disabled={busy}
              onClick={() => setDisputing((d) => !d)}
            >
              Sai chỗ này
            </button>
          </div>
          {disputing && (
            <div className="flex gap-2">
              <input
                className="input flex-1"
                placeholder="Khoản nào sai?"
                maxLength={500}
                value={note}
                onChange={(e) => setNote(e.target.value)}
              />
              <button
                className="btn-ghost"
                disabled={busy || !note.trim()}
                onClick={() =>
                  run(async () => {
                    await settlement.confirm(
                      sandbox,
                      as,
                      fundId,
                      "dispute",
                      note,
                    );
                    setDisputing(false);
                  }, "Đã báo chủ quỹ")
                }
              >
                Gửi
              </button>
            </div>
          )}

          {s.is_owner && (
            <div className="space-y-2 rounded-lg bg-neutral-50 p-3">
              <p className="text-xs text-neutral-500">
                Quỹ còn {vnd(s.fund_balance)}
                {!!s.cash_held && (
                  <> · bạn đang giữ {vnd(s.cash_held)} tiền mặt</>
                )}
              </p>
              {s.disputes?.map((d, i) => (
                <p key={i} className="text-xs text-rose-700">
                  {d.name} báo sai: {d.note}
                </p>
              ))}
              {!!s.unassigned && (
                <p className="text-xs text-rose-700">
                  Còn {vnd(s.unassigned)} trong quỹ chưa gán người góp (tab
                  Quỹ).
                </p>
              )}
              {s.open_bill_ids?.map((id, i) => (
                <div
                  key={id}
                  className="flex items-center justify-between gap-2 rounded-lg bg-amber-50 p-2 text-xs text-amber-900"
                >
                  <span>Bill {i + 1} chưa chia được (chưa có món)</span>
                  <button
                    className="btn-ghost px-2 py-1 text-xs"
                    disabled={busy}
                    onClick={() =>
                      run(async () => {
                        await settlement.splitEqual(sandbox, as, id);
                        await refresh();
                      }, "Đã chia đều bill cho cả nhóm")
                    }
                  >
                    Chia đều cho cả nhóm
                  </button>
                </div>
              ))}
              <div className="flex gap-2">
                <button
                  className="btn-primary"
                  disabled={busy || !s.can_settle}
                  onClick={() =>
                    run(async () => {
                      const r = await settlement.settle(sandbox, as, fundId);
                      if (r.result === "waiting")
                        throw new Error(
                          `Đang đợi ${r.owing.length} người góp phần thiếu, đã nhắn riêng`,
                        );
                    }, "Đã tất toán")
                  }
                >
                  Tất toán
                </button>
                <button
                  className="btn-ghost"
                  disabled={busy}
                  onClick={() =>
                    run(
                      () => settlement.resend(sandbox, as, fundId),
                      "Đã gửi lại bảng",
                    )
                  }
                >
                  Gửi lại bảng
                </button>
              </div>
            </div>
          )}
        </div>
      )}
      <ActionNote message={message} />

      {wrapped && (
        <div className="rounded-xl bg-neutral-900 p-4 text-white">
          <p className="text-xs uppercase tracking-wide text-neutral-400">
            Trip Wrapped
          </p>
          <p className="mt-1 text-base font-semibold">
            {wrapped.destination ?? wrapped.title}
          </p>
          <ul className="mt-2 space-y-1 text-xs">
            {wrapped.lines.map((l) => (
              <li key={l}>{l}</li>
            ))}
          </ul>
          <div className="mt-3 flex flex-wrap gap-2">
            <button
              className="rounded-lg bg-white px-3 py-1 text-xs font-medium text-neutral-900"
              onClick={() => downloadWrapped(wrapped)}
            >
              Tải ảnh PNG
            </button>
            {s.is_owner && !s.carry.carried_to && onNextTrip && (
              <button
                className="rounded-lg bg-emerald-400 px-3 py-1 text-xs font-medium text-neutral-900"
                onClick={() => onNextTrip(fundId)}
              >
                Chuyến sau đi đâu?
                {s.carry.reserved > 0 &&
                  ` (mang theo ${vnd(s.carry.reserved)})`}
              </button>
            )}
          </div>
          {wrapped.ai_written && (
            <p className="mt-2 text-[11px] text-neutral-400">
              Câu do AI viết từ số liệu của chuyến
            </p>
          )}
        </div>
      )}

      {report && <TripReport report={report} closed={s.status === "closed"} />}
    </div>
  );
}

const catIcon: Record<string, string> = {
  "Đi lại": "plane",
  transport: "plane",
  "Chỗ ở": "pin",
  stay: "pin",
  "Ăn uống": "receipt",
  food: "receipt",
  "Vui chơi": "ticket",
  activity: "ticket",
  "Dự phòng": "shield",
  buffer: "shield",
};

function Section({
  title,
  children,
}: {
  title: string;
  children: React.ReactNode;
}) {
  return (
    <section className="rounded-2xl bg-white p-3 shadow-sm ring-1 ring-neutral-100">
      <p className="mb-2 text-[11px] font-semibold uppercase tracking-wide text-neutral-500">
        {title}
      </p>
      {children}
    </section>
  );
}

/** Báo cáo sau chuyến (03/12): 3 số chính, câu tóm tắt, dự toán so với thực chi, khoản chi, số dư từng người. */
function TripReport({ report, closed }: { report: Report; closed: boolean }) {
  const refunded = report.balances.reduce(
    (a, b) => a + Math.max(b.balance, 0),
    0,
  );
  const pct =
    report.budget > 0
      ? Math.min(100, Math.round((report.spent / report.budget) * 100))
      : 0;
  const saved = report.budget - report.spent;
  return (
    <div className="space-y-3">
      <section className="rounded-2xl bg-neutral-900 p-4 text-white shadow-sm">
        <p className="text-[11px] font-semibold uppercase tracking-wide text-neutral-400">
          Báo cáo chuyến
        </p>
        <div className="mt-2 grid grid-cols-3 gap-2">
          {[
            ["Đã thu", report.income_total],
            ["Đã chi", report.spent],
            [closed ? "Đã hoàn" : "Sẽ hoàn", refunded],
          ].map(([k, v]) => (
            <div key={k as string}>
              <p className="text-[11px] text-neutral-400">{k}</p>
              <p className="text-sm font-semibold tabular-nums">
                {vnd(v as number)}
              </p>
            </div>
          ))}
        </div>
        {report.budget > 0 && (
          <div className="mt-3">
            <div className="h-1.5 overflow-hidden rounded-full bg-white/15">
              <div
                className="h-full rounded-full bg-emerald-400"
                style={{ width: `${pct}%` }}
              />
            </div>
            <p className="mt-1.5 text-[11px] text-neutral-300">
              Chi {pct}% dự toán {vnd(report.budget)}
              {saved > 0
                ? ` · tiết kiệm ${vnd(saved)}`
                : saved < 0
                  ? ` · vượt ${vnd(-saved)}`
                  : ""}
            </p>
          </div>
        )}
      </section>

      <Section
        title={
          report.ai_written ? "Tóm tắt · AI viết từ số liệu quỹ" : "Tóm tắt"
        }
      >
        <p className="text-sm leading-relaxed">{report.summary}</p>
        {report.highlights.length > 0 && (
          <ul className="mt-2 space-y-1.5">
            {report.highlights.map((h) => (
              <li key={h} className="flex gap-2 text-xs text-neutral-700">
                <Icon
                  name="check"
                  className="mt-0.5 h-3.5 w-3.5 shrink-0 text-emerald-600"
                />
                <span>{h}</span>
              </li>
            ))}
          </ul>
        )}
      </Section>

      <Section title="Dự toán so với thực chi">
        <ul className="space-y-2.5">
          {report.by_category.map((c) => {
            const diff = c.budget != null ? c.budget - c.actual : 0;
            const w = c.budget
              ? Math.min(100, Math.round((c.actual / c.budget) * 100))
              : 100;
            return (
              <li key={c.category} className="text-xs">
                <div className="flex items-center gap-2">
                  <Icon
                    name={catIcon[c.category] ?? "wallet"}
                    className="h-4 w-4 shrink-0 text-neutral-400"
                  />
                  <span className="flex-1 font-medium">{c.category}</span>
                  <span className="tabular-nums">
                    {vnd(c.actual)}
                    {c.budget != null && (
                      <span className="text-neutral-400">
                        {" "}
                        / {vnd(c.budget)}
                      </span>
                    )}
                  </span>
                </div>
                <div className="mt-1 flex items-center gap-2 pl-6">
                  <div className="h-1 flex-1 overflow-hidden rounded-full bg-neutral-100">
                    <div
                      className={`h-full rounded-full ${diff < 0 ? "bg-rose-500" : "bg-brand-600"}`}
                      style={{ width: `${w}%` }}
                    />
                  </div>
                  {c.budget != null && diff !== 0 && (
                    <span
                      className={`text-[10px] font-semibold tabular-nums ${diff < 0 ? "text-rose-700" : "text-emerald-700"}`}
                    >
                      {diff < 0
                        ? `Vượt ${vnd(-diff)}`
                        : c.actual === 0
                          ? "Chưa chi"
                          : `Dư ${vnd(diff)}`}
                    </span>
                  )}
                </div>
              </li>
            );
          })}
        </ul>
      </Section>

      <Section title={`Khoản chi · ${report.expenses.length}`}>
        <ul className="divide-y divide-neutral-100">
          {report.expenses.map((e) => (
            <li key={e.id} className="flex items-start gap-2.5 py-2 text-xs">
              <span className="grid h-8 w-8 shrink-0 place-items-center rounded-full bg-neutral-100 text-neutral-600">
                <Icon
                  name={catIcon[e.category] ?? "receipt"}
                  className="h-4 w-4"
                />
              </span>
              <div className="min-w-0 flex-1">
                <p className="line-clamp-2 font-medium">
                  {e.merchant || e.category}
                </p>
                <p className="mt-0.5 text-[11px] text-neutral-500">
                  {e.advanced_by ? `${e.advanced_by} trả hộ` : "Trả từ quỹ"}
                  {e.has_receipt
                    ? " · có hóa đơn"
                    : e.no_receipt_reason
                      ? ` · ${e.no_receipt_reason}`
                      : ""}
                </p>
              </div>
              <span className="shrink-0 font-semibold tabular-nums">
                {vnd(e.amount)}
              </span>
            </li>
          ))}
        </ul>
      </Section>

      <Section title="Số dư từng người">
        <ul className="divide-y divide-neutral-100">
          {report.balances.map((b) => (
            <li
              key={b.user_id}
              className="flex items-center gap-2.5 py-2 text-xs"
            >
              <span className="grid h-8 w-8 shrink-0 place-items-center rounded-full bg-brand-50 text-[11px] font-semibold text-brand-700">
                {b.name.charAt(0)}
              </span>
              <div className="min-w-0 flex-1">
                <p className="font-medium">{b.name}</p>
                <p className="text-[11px] text-neutral-500 tabular-nums">
                  Góp {vnd(b.contributed)} · Tiêu {vnd(b.spent)}
                </p>
              </div>
              <span
                className={`rounded-full px-2 py-0.5 text-[11px] font-semibold tabular-nums ${b.balance < 0 ? "bg-rose-50 text-rose-700" : b.balance > 0 ? "bg-emerald-50 text-emerald-700" : "bg-neutral-100 text-neutral-600"}`}
              >
                {b.balance > 0
                  ? `${closed ? "Đã hoàn" : "Nhận lại"} ${vnd(b.balance)}`
                  : b.balance < 0
                    ? `Góp thêm ${vnd(-b.balance)}`
                    : "Cân bằng"}
              </span>
            </li>
          ))}
        </ul>
        {report.income.length > 0 && (
          <p className="mt-2 border-t border-neutral-100 pt-2 text-[11px] text-neutral-500">
            Tiền vào quỹ:{" "}
            {report.income
              .map(
                (i) => `${sourceLabel[i.source] ?? i.source} ${vnd(i.amount)}`,
              )
              .join(" · ")}
          </p>
        )}
      </Section>
    </div>
  );
}
