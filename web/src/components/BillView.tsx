"use client";

import { ChangeEvent, FormEvent, ReactNode, useCallback, useEffect, useRef, useState } from "react";

import { BillConfirm } from "@/components/BillConfirm";
import { Icon } from "@/components/Icon";
import { BillLines, bills, Expense, ExpenseSummary, ItemKind, Sandbox, vnd } from "@/lib/api";
import { useAction } from "@/lib/useAction";

const MAX_BYTES = 2 * 1024 * 1024;

/** Ảnh trên 2 MB: thu nhỏ (cạnh dài 1600px) và nén JPEG ở trình duyệt (TS §2). */
async function shrink(file: File): Promise<Blob> {
  if (file.size <= MAX_BYTES) return file;
  const img = await createImageBitmap(file);
  const scale = Math.min(1, 1600 / Math.max(img.width, img.height));
  const canvas = document.createElement("canvas");
  canvas.width = Math.round(img.width * scale);
  canvas.height = Math.round(img.height * scale);
  canvas.getContext("2d")!.drawImage(img, 0, 0, canvas.width, canvas.height);
  return new Promise((ok, fail) => canvas.toBlob((b) => (b ? ok(b) : fail(new Error("không nén được ảnh"))), "image/jpeg", 0.8));
}

const receiptLabel: Record<string, string> = {
  reading: "Đang đọc bill…",
  ai: "AI đọc bill, kiểm lại giúp mình",
  fallback: "Dữ liệu dự phòng: chưa đọc được bill, nhập món tay",
  manual: "Đã sửa tay",
};

type Tone = "ok" | "wait" | "bad" | "muted" | "info";

const toneBox: Record<Tone, string> = {
  ok: "bg-emerald-50 text-emerald-700",
  wait: "bg-amber-50 text-amber-800",
  bad: "bg-rose-50 text-rose-700",
  info: "bg-sky-50 text-sky-800",
  muted: "bg-neutral-100 text-neutral-600",
};

/** Trạng thái khoản chi (TS §6: draft|voting|approved|rejected|paid|contested, và cancelled khi người gửi hủy). */
function billStatus(status: string, payer: string): { label: string; tone: Tone } {
  switch (status) {
    case "paid":
      return { label: payer === "fund" ? "Quỹ đã chi" : "Đã ghi", tone: "ok" };
    case "draft":
      return { label: "Chờ chủ quỹ xác nhận", tone: "wait" };
    case "voting":
      return { label: "Đang biểu quyết", tone: "wait" };
    case "approved":
      return { label: "Đã duyệt", tone: "ok" };
    case "rejected":
      return { label: "Bị từ chối", tone: "bad" };
    case "contested":
      return { label: "Bị phản đối", tone: "bad" };
    case "cancelled":
      return { label: "Đã hủy", tone: "muted" };
    default:
      return { label: status, tone: "muted" };
  }
}

function Pill({ tone, children }: { tone: Tone; children: ReactNode }) {
  return <span className={`inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-medium ${toneBox[tone]}`}>{children}</span>;
}

/** Dải thông báo có icon: một ý, một màu, đọc được ngay cả khi không nhìn màu. */
function Banner({ tone, icon, children }: { tone: Tone; icon: string; children: ReactNode }) {
  return (
    <div role="status" className={`flex items-start gap-2 rounded-xl px-3 py-2.5 text-xs leading-relaxed ${toneBox[tone]}`}>
      <Icon name={icon} className="mt-0.5 h-4 w-4 shrink-0" />
      <div className="min-w-0 flex-1">{children}</div>
    </div>
  );
}

const card = "rounded-2xl bg-white p-4 shadow-sm ring-1 ring-neutral-100";
const focusRing = "focus-within:ring-2 focus-within:ring-brand-500 focus-visible:ring-2 focus-visible:ring-brand-500";

/** Màn Bill (TS §8): gửi bill, danh sách bill của quỹ, chi tiết một bill. */
export function BillView({
  sandbox,
  as,
  fundId,
  openId,
  onOpen,
}: {
  sandbox: Sandbox;
  as: string;
  fundId: string;
  openId: string | null;
  onOpen: (id: string | null) => void;
}) {
  const [list, setList] = useState<ExpenseSummary[]>([]);
  // Ảnh từ nút Chụp (camera sau trên điện thoại) hoặc Chọn ảnh; laptop thì cả hai mở hộp chọn file.
  const [photo, setPhoto] = useState<File | null>(null);
  const [preview, setPreview] = useState<string | null>(null);
  const a = useAction();
  useEffect(() => {
    if (!photo) return setPreview(null);
    const url = URL.createObjectURL(photo);
    setPreview(url);
    return () => URL.revokeObjectURL(url);
  }, [photo]);
  // Số tiền điền sẵn từ tổng AI đọc trên bill; người gửi vẫn sửa được trước khi bấm Gửi. Chỉ giữ chữ số, hiển thị có dấu chấm.
  const [amount, setAmount] = useState("");
  const [payer, setPayer] = useState<"member" | "fund">("member");
  const [read, setRead] = useState<"idle" | "reading" | "ai" | "summed" | "fallback">("idle");
  const picked = useRef<File | null>(null);
  const pick = (f: File | null) => {
    picked.current = f;
    setPhoto(f);
    setRead(f ? "reading" : "idle");
    if (!f) return;
    const done = (total: number | null, summed = false) => {
      if (picked.current !== f) return; // đã đổi hoặc bỏ ảnh trong lúc đọc
      if (total) setAmount((cur) => cur || String(total));
      setRead(!total ? "fallback" : summed ? "summed" : "ai");
    };
    shrink(f)
      .then((b) => bills.read(sandbox, as, fundId, b))
      .then((r) => done(r.total, r.summed))
      .catch(() => done(null));
  };
  const onPick = (e: ChangeEvent<HTMLInputElement>) => {
    const f = e.target.files?.[0];
    if (f) pick(f);
    e.target.value = "";
  };

  const refresh = useCallback(async () => {
    setList((await bills.list(sandbox, as, fundId).catch(() => ({ items: [] }))).items);
  }, [sandbox, as, fundId]);
  useEffect(() => {
    refresh();
    const t = setInterval(refresh, 3000);
    return () => clearInterval(t);
  }, [refresh]);

  const submit = async (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    // Lấy form trước mọi await: sau await, React đã trả `currentTarget` về null.
    const target = e.currentTarget;
    const d = new FormData(target);
    const file = photo;
    const form = new FormData();
    form.set("amount", amount);
    form.set("payer", payer);
    if (file instanceof File && file.size > 0) form.set("image", await shrink(file), "bill.jpg");
    const reason = String(d.get("reason") ?? "").trim();
    if (reason) form.set("no_receipt_reason", reason);
    await a.run(async () => {
      const r = await bills.create(sandbox, as, fundId, form);
      target.reset();
      setAmount("");
      setPayer("member");
      pick(null);
      await refresh();
      onOpen(r.expense_id);
    }, "Đã gửi bill");
  };

  if (openId) return <BillDetail sandbox={sandbox} as={as} id={openId} onBack={() => onOpen(null)} />;

  const readChip = {
    reading: { tone: "info" as Tone, icon: "spinner", spin: true, text: "Đang đọc bill…" },
    ai: { tone: "ok" as Tone, icon: "sparkle", spin: false, text: "AI đã đọc số tiền. Kiểm lại giúp mình nhé" },
    summed: { tone: "wait" as Tone, icon: "alert", spin: false, text: "Bill không in tổng, mình cộng từ các món. Kiểm lại giúp mình" },
    fallback: { tone: "muted" as Tone, icon: "info", spin: false, text: "Chưa đọc được bill, bạn nhập số tiền giúp mình" },
  }[read === "idle" ? "fallback" : read];

  return (
    <div className="space-y-5 text-sm">
      <form onSubmit={submit} className={`${card} space-y-4`}>
        <div>
          <h2 className="text-base font-semibold">Gửi bill</h2>
          <p className="text-xs text-neutral-500">Chụp bill, AI đọc số tiền giúp bạn. Bạn chỉ cần kiểm lại.</p>
        </div>

        {preview ? (
          <div className="overflow-hidden rounded-2xl bg-neutral-100 ring-1 ring-neutral-200">
            {/* eslint-disable-next-line @next/next/no-img-element -- ảnh tạm từ máy, không qua next/image */}
            <img src={preview} alt="Ảnh bill sẽ gửi" className="max-h-64 w-full object-contain" />
            <div className="grid grid-cols-2 divide-x divide-neutral-200 border-t border-neutral-200 bg-white text-sm font-medium">
              <label className={`flex min-h-11 cursor-pointer items-center justify-center gap-1.5 text-brand-700 ${focusRing}`}>
                <Icon name="camera" className="h-4 w-4" />
                Đổi ảnh
                <input type="file" accept="image/jpeg,image/png,image/webp" className="sr-only" onChange={onPick} aria-label="Đổi ảnh bill" />
              </label>
              <button type="button" className={`flex min-h-11 items-center justify-center gap-1.5 text-neutral-600 outline-none ${focusRing}`} onClick={() => pick(null)}>
                <Icon name="close" className="h-4 w-4" />
                Bỏ ảnh
              </button>
            </div>
          </div>
        ) : (
          <div className="rounded-2xl border border-dashed border-brand-100 bg-brand-50/40 p-4 text-center">
            <span className="mx-auto grid h-12 w-12 place-items-center rounded-full bg-white text-brand-600 shadow-sm ring-1 ring-brand-100">
              <Icon name="receipt" className="h-6 w-6" />
            </span>
            <p className="mt-2 font-medium">Chụp hoặc chọn ảnh bill</p>
            <div className="mt-3 grid grid-cols-2 gap-2">
              <label className={`btn-primary flex min-h-11 cursor-pointer items-center justify-center gap-1.5 ${focusRing}`}>
                <Icon name="camera" className="h-4 w-4" />
                Chụp bill
                <input type="file" accept="image/jpeg,image/png,image/webp" capture="environment" className="sr-only" onChange={onPick} aria-label="Chụp ảnh bill" />
              </label>
              <label className={`btn-ghost flex min-h-11 cursor-pointer items-center justify-center gap-1.5 ${focusRing}`}>
                <Icon name="image" className="h-4 w-4" />
                Chọn ảnh
                <input type="file" accept="image/jpeg,image/png,image/webp" className="sr-only" onChange={onPick} aria-label="Chọn ảnh bill" />
              </label>
            </div>
          </div>
        )}

        {read !== "idle" && (
          <div role="status" aria-live="polite" className={`flex items-start gap-2 rounded-xl px-3 py-2 text-xs ${toneBox[readChip.tone]}`}>
            <Icon name={readChip.icon} className={`mt-0.5 h-4 w-4 shrink-0 ${readChip.spin ? "animate-spin" : ""}`} />
            <span>{readChip.text}</span>
          </div>
        )}

        <label className="block">
          <span className="text-xs font-medium text-neutral-600">Số tiền đã trả</span>
          <span className="relative mt-1 block">
            <input
              name="amount"
              inputMode="numeric"
              autoComplete="off"
              required
              className="input !mt-0 pr-9 text-2xl font-semibold tabular-nums"
              placeholder={read === "reading" ? "Đang đọc…" : "0"}
              value={amount ? Number(amount).toLocaleString("vi-VN") : ""}
              onChange={(e) => setAmount(e.target.value.replace(/\D/g, "").slice(0, 10))}
            />
            <span className="pointer-events-none absolute right-3 top-1/2 -translate-y-1/2 text-lg text-neutral-400">đ</span>
          </span>
        </label>

        <fieldset>
          <legend className="text-xs font-medium text-neutral-600">Ai trả</legend>
          <div role="radiogroup" className="mt-1 grid grid-cols-2 gap-1 rounded-xl bg-neutral-100 p-1">
            {(
              [
                ["member", "Tôi ứng tiền túi"],
                ["fund", "Quỹ trả"],
              ] as const
            ).map(([v, label]) => (
              <button
                key={v}
                type="button"
                role="radio"
                aria-checked={payer === v}
                onClick={() => setPayer(v)}
                className={`min-h-10 rounded-lg px-2 text-sm font-medium outline-none ${focusRing} ${payer === v ? "bg-white text-brand-700 shadow-sm" : "text-neutral-600"}`}
              >
                {label}
              </button>
            ))}
          </div>
          <p className="mt-1.5 text-xs text-neutral-500">
            {payer === "fund"
              ? "Chủ quỹ xác nhận chi từ quỹ, hoặc cả nhóm biểu quyết nếu khoản lớn."
              : "Khoản này được cộng vào phần đã góp của bạn khi tất toán."}
          </p>
        </fieldset>

        {!photo && (
          <label className="block">
            <span className="text-xs font-medium text-neutral-600">Lý do không có bill</span>
            <input name="reason" required className="input" placeholder="Ví dụ: trả tiền mặt, quán không xuất bill" maxLength={200} />
          </label>
        )}

        <button className="btn-primary flex min-h-12 w-full items-center justify-center gap-2 text-base" disabled={a.busy}>
          {a.busy ? (
            <>
              <Icon name="spinner" className="h-4 w-4 animate-spin" />
              Đang gửi…
            </>
          ) : (
            <>Gửi bill{amount ? ` · ${vnd(Number(amount))}` : ""}</>
          )}
        </button>
        <Note message={a.message} />
      </form>

      <section className="space-y-2" aria-label="Bill của quỹ">
        <div className="flex items-baseline justify-between px-1">
          <h2 className="text-base font-semibold">Bill của quỹ</h2>
          {list.length > 0 && <span className="text-xs text-neutral-500">{list.length} bill</span>}
        </div>
        {list.length === 0 && (
          <div className="rounded-2xl border border-dashed border-neutral-200 px-4 py-8 text-center">
            <span className="mx-auto grid h-11 w-11 place-items-center rounded-full bg-neutral-100 text-neutral-400">
              <Icon name="receipt" className="h-5 w-5" />
            </span>
            <p className="mt-2 font-medium text-neutral-700">Chưa có bill nào</p>
            <p className="text-xs text-neutral-500">Bill đầu tiên bạn gửi sẽ hiện ở đây.</p>
          </div>
        )}
        {list.map((x) => {
          const s = billStatus(x.status, x.payer);
          return (
            <button
              key={x.id}
              className={`flex min-h-16 w-full items-center gap-3 rounded-2xl bg-white p-3 text-left shadow-sm ring-1 ring-neutral-100 outline-none active:bg-neutral-50 ${focusRing}`}
              onClick={() => onOpen(x.id)}
            >
              <span className="grid h-10 w-10 shrink-0 place-items-center rounded-xl bg-brand-50 text-brand-600">
                <Icon name="receipt" className="h-5 w-5" />
              </span>
              <span className="min-w-0 flex-1">
                <span className="block truncate font-medium">{x.merchant || "Bill"}</span>
                <span className="block truncate text-xs text-neutral-500">
                  {x.created_by} · {x.payer === "fund" ? "quỹ trả" : "ứng tiền túi"}
                  {x.receipt_state === "reading" && " · đang đọc"}
                  {!x.receipt_state && " · không hóa đơn"}
                </span>
              </span>
              <span className="flex shrink-0 flex-col items-end gap-1">
                <span className="font-semibold tabular-nums">{vnd(x.amount)}</span>
                <Pill tone={s.tone}>{s.label}</Pill>
              </span>
            </button>
          );
        })}
      </section>
    </div>
  );
}

/** Kết quả một thao tác: xanh khi xong, đỏ khi lỗi, có icon để không chỉ dựa vào màu. */
function Note({ message }: { message: { ok: boolean; text: string } | null }) {
  if (!message) return null;
  return (
    <Banner tone={message.ok ? "ok" : "bad"} icon={message.ok ? "circle-check" : "alert"}>
      {message.text}
    </Banner>
  );
}

function BillDetail({ sandbox, as, id, onBack }: { sandbox: Sandbox; as: string; id: string; onBack: () => void }) {
  const [bill, setBill] = useState<Expense | null>(null);
  const [img, setImg] = useState<string | null>(null);
  const [editing, setEditing] = useState(false);
  const a = useAction();

  const refresh = useCallback(async () => {
    setBill(await bills.get(sandbox, as, id).catch(() => null));
  }, [sandbox, as, id]);
  useEffect(() => {
    refresh();
    const t = setInterval(refresh, 2000);
    return () => clearInterval(t);
  }, [refresh]);

  const hasImage = !!bill?.receipt;
  useEffect(() => {
    if (!hasImage) return;
    let url: string | null = null;
    bills.receiptUrl(sandbox, as, id).then((u) => setImg((url = u))).catch(() => setImg(null));
    return () => {
      if (url) URL.revokeObjectURL(url);
    };
  }, [sandbox, as, id, hasImage]);

  if (!bill)
    return (
      <p className="flex items-center gap-2 text-sm text-neutral-500">
        <Icon name="spinner" className="h-4 w-4 animate-spin" />
        Đang tải bill…
      </p>
    );

  /** Đặt phần của tôi: món của tôi, món không dùng, có mặt hay không. */
  const setMine = (change: { mine?: string; skip?: string; clear?: string; present?: boolean }) => {
    const mine = new Set(bill.items.filter((i) => i.mine).map((i) => i.id));
    const skip = new Set(bill.items.filter((i) => i.excluded_me).map((i) => i.id));
    for (const [id, to] of [
      [change.mine, mine],
      [change.skip, skip],
      [change.clear, null],
    ] as const) {
      if (!id) continue;
      mine.delete(id);
      skip.delete(id);
      to?.add(id);
    }
    const body = { item_ids: [...mine], excluded_item_ids: [...skip], present: change.present ?? bill.me_present };
    a.run(async () => setBill(await bills.claims(sandbox, as, id, body)), "Đã cập nhật phần của bạn");
  };
  const reading = bill.receipt?.state === "reading";
  const s = billStatus(bill.status, bill.payer);
  // BL §7.6: tổng các món + phần phụ lệch tổng in trên bill tối đa 1.000đ thì coi là khớp.
  const matches = bill.receipt_total !== null && Math.abs(bill.items_total - bill.receipt_total) <= 1000;

  return (
    <div className="space-y-3 text-sm">
      <button className={`-ml-1 flex min-h-10 items-center gap-0.5 rounded-lg pr-2 text-sm font-medium text-brand-700 outline-none ${focusRing}`} onClick={onBack}>
        <Icon name="chevron-left" className="h-5 w-5" />
        Tất cả bill
      </button>

      <div className={card}>
        <p className="text-xs text-neutral-500">{bill.merchant || "Bill"}</p>
        <p className="mt-0.5 text-3xl font-semibold tabular-nums">{vnd(bill.amount)}</p>
        <div className="mt-3 flex flex-wrap items-center gap-1.5">
          <Pill tone={s.tone}>{s.label}</Pill>
          <Pill tone="muted">{bill.payer === "fund" ? "Quỹ trả" : `${bill.advanced_by} ứng tiền túi`}</Pill>
          <Pill tone="muted">{bill.split === "items" ? "Chia theo món" : bill.split === "flat" ? "Chia đều cả bill" : "Chia đều"}</Pill>
        </div>
        <p className="mt-2 text-xs text-neutral-500">{bill.created_by} gửi</p>
      </div>

      {bill.receipt?.state && (
        <Banner tone={bill.receipt.state === "fallback" ? "wait" : bill.receipt.state === "reading" ? "info" : "muted"} icon={bill.receipt.state === "reading" ? "spinner" : bill.receipt.state === "ai" ? "sparkle" : "info"}>
          {receiptLabel[bill.receipt.state]}
        </Banner>
      )}
      {bill.no_receipt_reason && (
        <Banner tone="wait" icon="info">
          Không có hóa đơn: {bill.no_receipt_reason}
        </Banner>
      )}
      {bill.duplicate_of && (
        <Banner tone="bad" icon="alert">
          Có thể trùng với một bill khác đã gửi.
        </Banner>
      )}
      {bill.status === "voting" && (
        <Banner tone="info" icon="clock">
          Đang chờ cả nhóm biểu quyết chi từ quỹ.
        </Banner>
      )}
      {bill.confirm && (
        <BillConfirm sandbox={sandbox} as={as} expenseId={id} state={bill.confirm} onChanged={setBill} />
      )}
      {bill.contest && (
        <Banner tone={bill.status === "contested" ? "bad" : "wait"} icon="alert">
          {bill.status === "contested" ? (
            <p>Quá nửa nhóm phản đối: {bill.advanced_by} tự chịu khoản này, quỹ không tính.</p>
          ) : (
            <p>
              Khoản ứng vượt ngưỡng · {bill.contest.objections}/{bill.contest.eligible} người phản đối
              {bill.contest.open ? ` · hạn ${new Date(bill.contest.until_sim).toLocaleString("vi-VN", { hour: "2-digit", minute: "2-digit", day: "2-digit", month: "2-digit" })}` : " · đã hết hạn phản đối, giữ nguyên"}
            </p>
          )}
          {bill.contest.can_object && (
            <button
              className="mt-2 min-h-9 rounded-full border border-rose-300 bg-white px-3 text-xs font-medium text-rose-700"
              disabled={a.busy}
              onClick={() => a.run(async () => setBill(await bills.object(sandbox, as, id)), "Đã ghi phản đối của bạn")}
            >
              Phản đối khoản này
            </button>
          )}
          {bill.contest.objected && <p className="mt-1 opacity-80">Bạn đã phản đối.</p>}
        </Banner>
      )}

      {img && (
        <button
          type="button"
          className={`block w-full overflow-hidden rounded-2xl bg-neutral-100 ring-1 ring-neutral-200 outline-none ${focusRing}`}
          onClick={() => window.open(img, "_blank")}
          aria-label="Xem ảnh bill lớn hơn"
        >
          {/* eslint-disable-next-line @next/next/no-img-element -- ảnh là blob URL tải kèm header xác thực, next/image không tối ưu được */}
          <img src={img} alt="Ảnh bill" className="max-h-56 w-full object-contain" />
        </button>
      )}

      {!reading && !editing && (
        <>
          <section className={card} aria-label="Các món">
            <div className="flex items-baseline justify-between">
              <h2 className="font-semibold">Các món</h2>
              {bill.items.length > 0 && <span className="text-xs text-neutral-500">{bill.items.length} món</span>}
            </div>
            {bill.items.length === 0 && <p className="mt-2 text-xs text-neutral-500">Chưa có món nào. Bấm “Sửa món” để nhập.</p>}
            <ul className="mt-1 divide-y divide-neutral-100">
              {bill.items.map((i) => (
                <li key={i.id} className="py-3">
                  <div className="flex items-start justify-between gap-3">
                    <span className="min-w-0">
                      <span className="font-medium">
                        {i.qty} × {i.name}
                      </span>{" "}
                      <Pill tone="muted">{i.kind === "personal" ? "riêng" : "chung"}</Pill>
                    </span>
                    <span className="shrink-0 font-medium tabular-nums">{vnd(i.qty * i.price)}</span>
                  </div>
                  {(i.claimed_by.length > 0 || i.excluded.length > 0) && (
                    <p className="mt-0.5 text-xs text-neutral-500">
                      {i.claimed_by.length > 0 && `Của ${i.claimed_by.join(", ")}`}
                      {i.claimed_by.length > 0 && i.excluded.length > 0 && " · "}
                      {i.excluded.length > 0 && `Không dùng: ${i.excluded.join(", ")}`}
                    </p>
                  )}
                  <div className="mt-2 flex gap-2">
                    <button
                      className={`flex min-h-9 items-center gap-1 rounded-full border px-3 text-xs font-medium ${i.mine ? "border-emerald-200 bg-emerald-50 text-emerald-700" : "border-neutral-200 text-neutral-600"}`}
                      aria-pressed={i.mine}
                      disabled={a.busy}
                      onClick={() => setMine(i.mine ? { clear: i.id } : { mine: i.id })}
                    >
                      {i.mine && <Icon name="check" className="h-3.5 w-3.5" />}
                      Của tôi
                    </button>
                    <button
                      className={`flex min-h-9 items-center gap-1 rounded-full border px-3 text-xs font-medium ${i.excluded_me ? "border-rose-200 bg-rose-50 text-rose-700" : "border-neutral-200 text-neutral-600"}`}
                      aria-pressed={i.excluded_me}
                      disabled={a.busy}
                      onClick={() => setMine(i.excluded_me ? { clear: i.id } : { skip: i.id })}
                    >
                      {i.excluded_me && <Icon name="check" className="h-3.5 w-3.5" />}
                      Không dùng
                    </button>
                  </div>
                </li>
              ))}
            </ul>

            {bill.items.length > 0 && (
              <dl className="mt-1 space-y-1.5 border-t border-neutral-100 pt-3 text-xs text-neutral-600">
                {bill.vat > 0 && (
                  <div className="flex justify-between">
                    <dt>VAT</dt>
                    <dd className="tabular-nums">{vnd(bill.vat)}</dd>
                  </div>
                )}
                {bill.service > 0 && (
                  <div className="flex justify-between">
                    <dt>Phí phục vụ</dt>
                    <dd className="tabular-nums">{vnd(bill.service)}</dd>
                  </div>
                )}
                {bill.discount > 0 && (
                  <div className="flex justify-between">
                    <dt>Giảm giá</dt>
                    <dd className="tabular-nums">−{vnd(bill.discount)}</dd>
                  </div>
                )}
                {(bill.vat > 0 || bill.service > 0 || bill.discount > 0) && <p className="text-[11px] text-neutral-400">Phần phụ chia theo tỷ lệ tiền món.</p>}
                <div className="flex justify-between text-sm font-semibold text-neutral-900">
                  <dt>Tổng cộng</dt>
                  <dd className="tabular-nums">{vnd(bill.items_total)}</dd>
                </div>
                {bill.receipt_total !== null && (
                  <div className={`flex items-center gap-1.5 ${matches ? "text-emerald-700" : "text-amber-700"}`}>
                    <Icon name={matches ? "circle-check" : "alert"} className="h-4 w-4 shrink-0" />
                    <dd>
                      {matches ? "Khớp" : "Lệch so với"} tổng in trên bill {vnd(bill.receipt_total)}
                    </dd>
                  </div>
                )}
              </dl>
            )}
          </section>

          <div className={`${card} !p-3`}>
            <button
              role="switch"
              aria-checked={bill.me_present}
              className="flex min-h-11 w-full items-center justify-between gap-3 text-left"
              disabled={a.busy}
              onClick={() => setMine({ present: !bill.me_present })}
            >
              <span>
                <span className="block font-medium">Tôi có mặt</span>
                <span className="block text-xs text-neutral-500">{bill.me_present ? "Bạn được chia phần của bill này." : "Bạn không bị chia phần của bill này."}</span>
              </span>
              <span className={`relative h-6 w-11 shrink-0 rounded-full transition-colors ${bill.me_present ? "bg-brand-600" : "bg-neutral-300"}`}>
                <span className={`absolute top-0.5 h-5 w-5 rounded-full bg-white shadow transition-all ${bill.me_present ? "left-[22px]" : "left-0.5"}`} />
              </span>
            </button>
          </div>

          {(bill.can_edit || bill.can_cancel) && (
            <div className="flex items-center gap-2">
              {bill.can_edit && (
                <button className="btn-ghost flex min-h-11 flex-1 items-center justify-center" onClick={() => setEditing(true)}>
                  Sửa món
                </button>
              )}
              {bill.can_cancel && (
                <button
                  className="min-h-11 flex-1 rounded-xl border border-rose-200 bg-white px-4 text-sm font-medium text-rose-700 disabled:opacity-50"
                  disabled={a.busy}
                  onClick={() => a.run(() => bills.cancel(sandbox, as, id).then(refresh), "Đã hủy bill")}
                >
                  Hủy bill
                </button>
              )}
            </div>
          )}

          <section className={card} aria-label="Phần chia">
            {"shares" in bill.result ? (
              <>
                <div className="flex items-baseline justify-between">
                  <h2 className="font-semibold">Phần chia</h2>
                  <span className="text-xs text-neutral-500">Tổng {vnd(bill.amount)}</span>
                </div>
                <ul className="mt-2 space-y-1">
                  {bill.result.shares.map((sh) => {
                    const me = sh.user_id === as;
                    return (
                      <li key={sh.user_id} className={`flex items-center gap-3 rounded-xl px-2 py-2 ${me ? "bg-brand-50" : ""}`}>
                        <span className={`grid h-8 w-8 shrink-0 place-items-center rounded-full text-xs font-semibold ${me ? "bg-brand-600 text-white" : "bg-neutral-100 text-neutral-600"}`}>
                          {sh.name.charAt(0)}
                        </span>
                        <span className="flex-1 font-medium">
                          {sh.name}
                          {me && <span className="ml-1 text-xs font-normal text-brand-700">(bạn)</span>}
                        </span>
                        <span className="font-semibold tabular-nums">{vnd(sh.amount)}</span>
                      </li>
                    );
                  })}
                </ul>
              </>
            ) : (
              <Banner tone="wait" icon="alert">
                <p className="font-medium">Cần hỏi lại trước khi chốt</p>
                <ul className="mt-1 list-disc space-y-0.5 pl-4">
                  {bill.result.questions.map((q) => (
                    <li key={q.text}>{q.text}</li>
                  ))}
                </ul>
              </Banner>
            )}
            {bill.absent.length > 0 && <p className="mt-3 text-xs text-neutral-500">Không có mặt: {bill.absent.map((x) => x.name).join(", ")}</p>}
          </section>
        </>
      )}
      {editing && (
        <EditItems
          bill={bill}
          onCancel={() => setEditing(false)}
          onSave={(lines) =>
            a.run(async () => {
              setBill(await bills.editItems(sandbox, as, id, lines));
              setEditing(false);
            }, "Đã lưu các món")
          }
        />
      )}
      <Note message={a.message} />
    </div>
  );
}

type Row = { name: string; qty: number; price: number; kind_guess: ItemKind };

/** Sửa tay món và phần phụ khi AI đọc sai hoặc không đọc được. */
function EditItems({ bill, onSave, onCancel }: { bill: Expense; onSave: (l: BillLines) => void; onCancel: () => void }) {
  const [rows, setRows] = useState<Row[]>(
    bill.items.length > 0
      ? bill.items.map((i) => ({ name: i.name, qty: i.qty, price: i.price, kind_guess: i.kind }))
      : [{ name: "", qty: 1, price: 0, kind_guess: "shared" }],
  );
  const [merchant, setMerchant] = useState(bill.merchant);
  const [total, setTotal] = useState(bill.receipt_total ?? bill.amount);
  const [extras, setExtras] = useState({ vat: bill.vat, service: bill.service, discount: bill.discount });
  const set = (i: number, patch: Partial<Row>) => setRows((r) => r.map((x, j) => (j === i ? { ...x, ...patch } : x)));
  const num = (v: string) => Math.max(0, Math.round(Number(v) || 0));
  const label = "text-xs font-medium text-neutral-600";

  return (
    <div className={`${card} space-y-4`}>
      <h2 className="font-semibold">Sửa món</h2>
      <label className="block">
        <span className={label}>Tên quán</span>
        <input className="input" value={merchant} onChange={(e) => setMerchant(e.target.value)} placeholder="Tên quán" />
      </label>

      <div className="space-y-3">
        {rows.map((r, i) => (
          <div key={i} className="space-y-2 rounded-xl bg-neutral-50 p-3">
            <input className="input !mt-0" value={r.name} onChange={(e) => set(i, { name: e.target.value })} placeholder="Tên món" aria-label={`Tên món ${i + 1}`} />
            <div className="grid grid-cols-[4.5rem_1fr_6.5rem] gap-2">
              <label>
                <span className="text-[11px] text-neutral-500">SL</span>
                <input className="input !mt-0.5" type="number" inputMode="numeric" min={1} max={99} value={r.qty} onChange={(e) => set(i, { qty: num(e.target.value) })} aria-label={`Số lượng món ${i + 1}`} />
              </label>
              <label>
                <span className="text-[11px] text-neutral-500">Đơn giá (đ)</span>
                <input className="input !mt-0.5" type="number" inputMode="numeric" min={0} value={r.price} onChange={(e) => set(i, { price: num(e.target.value) })} aria-label={`Đơn giá món ${i + 1}`} />
              </label>
              <label>
                <span className="text-[11px] text-neutral-500">Loại</span>
                <select className="input !mt-0.5" value={r.kind_guess} onChange={(e) => set(i, { kind_guess: e.target.value as ItemKind })} aria-label={`Món ${i + 1} chung hay riêng`}>
                  <option value="shared">Chung</option>
                  <option value="personal">Riêng</option>
                </select>
              </label>
            </div>
          </div>
        ))}
        <button type="button" className="btn-ghost flex min-h-10 w-full items-center justify-center gap-1" onClick={() => setRows((r) => [...r, { name: "", qty: 1, price: 0, kind_guess: "shared" }])}>
          <Icon name="plus" className="h-4 w-4" />
          Thêm món
        </button>
      </div>

      <div className="grid grid-cols-2 gap-2">
        {(["vat", "service", "discount"] as const).map((k) => (
          <label key={k}>
            <span className={label}>{k === "vat" ? "VAT (đ)" : k === "service" ? "Phí phục vụ (đ)" : "Giảm giá (đ)"}</span>
            <input className="input" type="number" inputMode="numeric" min={0} value={extras[k]} onChange={(e) => setExtras((x) => ({ ...x, [k]: num(e.target.value) }))} />
          </label>
        ))}
        <label>
          <span className={label}>Tổng in trên bill (đ)</span>
          <input className="input" type="number" inputMode="numeric" min={1} value={total} onChange={(e) => setTotal(num(e.target.value))} />
        </label>
      </div>

      <div className="grid grid-cols-2 gap-2">
        <button className="btn-ghost min-h-11" onClick={onCancel}>
          Thôi
        </button>
        <button className="btn-primary min-h-11" onClick={() => onSave({ merchant, total, extras, items: rows.filter((r) => r.name.trim()), date: null })}>
          Lưu
        </button>
      </div>
    </div>
  );
}
