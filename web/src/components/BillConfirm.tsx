"use client";

import { useCallback, useEffect, useState } from "react";

import { Icon } from "@/components/Icon";
import { BillConfirmState, bills, Expense, Sandbox, vnd } from "@/lib/api";
import { ActionNote, useAction } from "@/lib/useAction";

const answerLabel = {
  ok: "Đúng",
  not_mine: "Không dùng",
  wrong: "Báo sai",
} as const;

/**
 * Xác nhận bill (03/12): ai có tên trong bill bấm Đúng / Tôi không dùng / Bill sai. Bill sai mở phiếu cả nhóm.
 * 12 giờ không bấm coi như đồng ý. Dùng ở thẻ tin nhắn và màn Bill; `state` có sẵn thì không tải lại.
 */
export function BillConfirm({
  sandbox,
  as,
  expenseId,
  state,
  onChanged,
  compact,
}: {
  sandbox: Sandbox;
  as: string;
  expenseId: string;
  state?: BillConfirmState | null;
  onChanged?: (bill: Expense) => void;
  compact?: boolean;
}) {
  const [bill, setBill] = useState<Expense | null>(null);
  const [wrong, setWrong] = useState(false);
  const [note, setNote] = useState("");
  const a = useAction();
  const load = useCallback(async () => {
    try {
      setBill(await bills.get(sandbox, as, expenseId));
    } catch {
      /* giữ trạng thái cũ */
    }
  }, [sandbox, as, expenseId]);
  useEffect(() => {
    if (state === undefined) load();
  }, [state, load]);
  const c = state === undefined ? bill?.confirm : state;
  if (!c) return null;

  const answer = (k: "ok" | "not_mine" | "wrong") =>
    a.run(
      async () => {
        const b = await bills.confirm(
          sandbox,
          as,
          expenseId,
          k,
          k === "wrong" ? note.trim() : undefined,
        );
        setBill(b);
        setWrong(false);
        onChanged?.(b);
      },
      k === "ok"
        ? "Đã xác nhận bill"
        : k === "not_mine"
          ? "Đã bỏ phần của bạn khỏi bill"
          : "Đã báo sai, mở phiếu cho cả nhóm",
    );

  const head = bill && !compact && (
    <p className="text-xs text-neutral-600">
      {bill.merchant || "Bill"} · {vnd(bill.amount)} · {bill.created_by} gửi
    </p>
  );

  return (
    <div className="mt-2 space-y-2 rounded-xl bg-neutral-50 p-2.5 text-xs">
      {head}
      <p className="flex items-center gap-1.5 font-medium">
        <Icon
          name={c.confirmed ? "circle-check" : "clock"}
          className={`h-4 w-4 ${c.confirmed ? "text-emerald-600" : "text-amber-600"}`}
        />
        {c.confirmed
          ? "Bill đã chốt, đã tính vào số dư"
          : c.vote_id
            ? "Có người báo sai: cả nhóm đang biểu quyết"
            : `${c.answered}/${c.required} người đã xác nhận`}
      </p>
      {!c.confirmed && c.waiting.length > 0 && (
        <p className="text-neutral-500">
          Chờ: {c.waiting.join(", ")}
          {c.until_sim &&
            ` · quá ${new Date(c.until_sim).toLocaleString("vi-VN", { hour: "2-digit", minute: "2-digit", day: "2-digit", month: "2-digit" })} không bấm coi như đồng ý`}
        </p>
      )}
      {!compact && c.answers.length > 0 && (
        <ul className="space-y-0.5 text-neutral-600">
          {c.answers.map((x) => (
            <li key={x.name}>
              {x.name}: {answerLabel[x.answer]}
              {x.note ? ` (\u201c${x.note}\u201d)` : ""}
            </li>
          ))}
        </ul>
      )}
      {c.my_answer && (
        <p className="text-neutral-600">
          Bạn đã chọn: {answerLabel[c.my_answer]}
        </p>
      )}
      {c.can_answer && !wrong && (
        <div className="grid grid-cols-3 gap-1.5">
          <button
            className="btn-primary px-2 py-1.5 text-xs"
            disabled={a.busy}
            onClick={() => answer("ok")}
          >
            Đúng
          </button>
          <button
            className="btn-ghost px-2 py-1.5 text-xs"
            disabled={a.busy}
            onClick={() => answer("not_mine")}
          >
            Tôi không dùng
          </button>
          <button
            className="btn-ghost px-2 py-1.5 text-xs text-rose-700"
            disabled={a.busy}
            onClick={() => setWrong(true)}
          >
            Bill sai
          </button>
        </div>
      )}
      {c.can_answer && wrong && (
        <div className="space-y-1.5">
          <input
            className="input w-full"
            placeholder="Sai chỗ nào? (vd. không phải chi tiêu chung, sai số tiền)"
            maxLength={300}
            value={note}
            onChange={(e) => setNote(e.target.value)}
          />
          <div className="flex gap-1.5">
            <button
              className="btn-primary px-3 py-1.5 text-xs"
              disabled={a.busy || !note.trim()}
              onClick={() => answer("wrong")}
            >
              Gửi, mở phiếu cho nhóm
            </button>
            <button
              className="btn-ghost px-3 py-1.5 text-xs"
              onClick={() => setWrong(false)}
            >
              Thôi
            </button>
          </div>
        </div>
      )}
      <ActionNote message={a.message} />
    </div>
  );
}
