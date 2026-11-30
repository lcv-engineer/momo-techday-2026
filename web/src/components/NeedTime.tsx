"use client";

import { useState } from "react";

// Ví Trả Sau giả lập: khớp BNPL_FEE / BNPL_DAYS ở crates/api/src/routes/obligations.rs (không phải biểu phí MoMo).
const BNPL_FEE = 0;
const BNPL_DAYS = 30;

import { funds, Sandbox } from "@/lib/api";
import { ActionNote, useAction } from "@/lib/useAction";

/**
 * "Tôi cần thêm thời gian" (BL §8.3): chỉ hiện khi chính người đó bấm. Chia 2 hoặc 3 đợt cách nhau 7 ngày,
 * hoặc lùi hạn 14 ngày. Không hỏi lý do.
 */
export function NeedTime({ sandbox, as, obligationId }: { sandbox: Sandbox; as: string; obligationId: string }) {
  const [open, setOpen] = useState(false);
  const a = useAction();
  if (!open) {
    return (
      <button className="btn-ghost" onClick={() => setOpen(true)}>
        Tôi cần thêm thời gian
      </button>
    );
  }
  return (
    <div className="mt-2 space-y-2 rounded-lg bg-white p-2">
      <p className="text-xs text-neutral-600">Chọn cách nào cũng được, nhóm chỉ thấy bạn đang hoàn thành phần góp.</p>
      <div className="flex flex-wrap gap-2">
        <button
          className="btn-ghost"
          disabled={a.busy}
          onClick={() => a.run(() => funds.needTime(sandbox, as, obligationId, "installment", 2), "Đã chia 2 đợt")}
        >
          Chia 2 đợt
        </button>
        <button
          className="btn-ghost"
          disabled={a.busy}
          onClick={() => a.run(() => funds.needTime(sandbox, as, obligationId, "installment", 3), "Đã chia 3 đợt")}
        >
          Chia 3 đợt
        </button>
        <button
          className="btn-ghost"
          disabled={a.busy}
          onClick={() => a.run(() => funds.needTime(sandbox, as, obligationId, "defer"), "Đã lùi hạn 14 ngày")}
        >
          Lùi hạn 14 ngày
        </button>
      </div>
      <div className="rounded-lg border border-neutral-200 p-2 text-xs text-neutral-600">
        <p>
          Ví Trả Sau (giả lập): góp đủ phần còn thiếu ngay, bạn trả lại trong {BNPL_DAYS} ngày, phí {BNPL_FEE.toLocaleString("vi-VN")}đ. Chỉ
          bạn biết; nhóm và chủ quỹ chỉ thấy bạn đã góp đủ.
        </p>
        <button
          className="btn-ghost mt-1"
          disabled={a.busy}
          onClick={() => a.run(() => funds.needTime(sandbox, as, obligationId, "bnpl"), "Ví Trả Sau đã góp thay bạn")}
        >
          Dùng Ví Trả Sau
        </button>
      </div>
      <ActionNote message={a.message} />
    </div>
  );
}
