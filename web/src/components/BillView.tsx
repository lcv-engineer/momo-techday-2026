"use client";

import { ChangeEvent, FormEvent, useCallback, useEffect, useRef, useState } from "react";

import { Icon } from "@/components/Icon";
import { BillLines, bills, Expense, ExpenseSummary, ItemKind, Sandbox, vnd } from "@/lib/api";
import { ActionNote, useAction } from "@/lib/useAction";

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

/** Màn Bill (TS §8): gửi bill, danh sách bill của quỹ, chi tiết một bill. */
export function BillView({
  sandbox,
  as,
  fundId,
  canFundPay,
  openId,
  onOpen,
}: {
  sandbox: Sandbox;
  as: string;
  fundId: string;
  /** Quỹ chưa lập (draft) chưa có tiền: chỉ ghi được khoản ứng tiền túi. */
  canFundPay: boolean;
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
  // Số tiền điền sẵn từ tổng AI đọc trên bill; người gửi vẫn sửa được trước khi bấm Gửi.
  const [amount, setAmount] = useState("");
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
    form.set("amount", String(d.get("amount") ?? ""));
    form.set("payer", String(d.get("payer") ?? "member"));
    if (file instanceof File && file.size > 0) form.set("image", await shrink(file), "bill.jpg");
    const reason = String(d.get("reason") ?? "").trim();
    if (reason) form.set("no_receipt_reason", reason);
    await a.run(async () => {
      const r = await bills.create(sandbox, as, fundId, form);
      target.reset();
      setAmount("");
      pick(null);
      await refresh();
      onOpen(r.expense_id);
    }, "Đã gửi bill");
  };

  if (openId) return <BillDetail sandbox={sandbox} as={as} id={openId} onBack={() => onOpen(null)} />;

  return (
    <div className="space-y-4 text-sm">
      <form onSubmit={submit} className="space-y-2 rounded-xl border border-neutral-200 p-3">
        <p className="text-xs font-medium">Chụp bill</p>
        <div className="flex gap-2">
          <label className="btn-ghost cursor-pointer">
            Chụp bill
            <input type="file" accept="image/jpeg,image/png,image/webp" capture="environment" className="sr-only" onChange={onPick} aria-label="Chụp ảnh bill" />
          </label>
          <label className="btn-ghost cursor-pointer">
            Chọn ảnh
            <input type="file" accept="image/jpeg,image/png,image/webp" className="sr-only" onChange={onPick} aria-label="Chọn ảnh bill" />
          </label>
        </div>
        {preview && (
          <div className="flex items-start gap-2">
            {/* eslint-disable-next-line @next/next/no-img-element -- ảnh tạm từ máy, không qua next/image */}
            <img src={preview} alt="Ảnh bill sẽ gửi" className="max-h-40 rounded-lg border border-neutral-200" />
            <button type="button" className="text-xs underline" onClick={() => pick(null)}>
              Bỏ ảnh
            </button>
          </div>
        )}
        <input
          name="amount"
          type="number"
          min={1}
          required
          className="input"
          placeholder={read === "reading" ? "Đang đọc bill…" : "Số tiền đã trả"}
          aria-label="Số tiền đã trả"
          value={amount}
          onChange={(e) => setAmount(e.target.value)}
        />
        {read !== "idle" && (
          <p className="text-xs text-neutral-500" aria-live="polite">
            {read === "fallback"
              ? "Chưa đọc được bill, nhập số tiền giúp mình"
              : read === "summed"
                ? "Bill không in tổng, mình cộng từ các món. Kiểm lại giúp mình"
                : receiptLabel[read]}
          </p>
        )}
        <select name="payer" className="input" defaultValue="member" aria-label="Ai trả">
          <option value="member">Tôi ứng tiền túi</option>
          {canFundPay && <option value="fund">Quỹ trả</option>}
        </select>
        <input name="reason" className="input" placeholder="Không có bill thì ghi lý do" aria-label="Lý do không có bill" />
        <button className="btn-primary w-full" disabled={a.busy}>
          Gửi bill
        </button>
        <ActionNote message={a.message} />
      </form>

      <div className="space-y-2">
        {list.length === 0 && <p className="text-xs text-neutral-500">Chưa có bill nào.</p>}
        {list.map((x) => (
          <button key={x.id} className="w-full rounded-xl border border-neutral-200 p-2 text-left" onClick={() => onOpen(x.id)}>
            <p className="font-medium">
              {x.merchant || "Bill"} · {vnd(x.amount)}
            </p>
            <p className="text-xs text-neutral-500">
              {x.created_by} · {x.payer === "fund" ? "quỹ trả" : "ứng tiền túi"} · {x.status === "cancelled" ? "đã hủy" : x.status}
              {x.receipt_state === "reading" && " · đang đọc"}
              {!x.receipt_state && " · không hóa đơn"}
            </p>
          </button>
        ))}
      </div>
    </div>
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

  if (!bill) return <p className="text-sm text-neutral-500">Đang tải bill…</p>;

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

  return (
    <div className="space-y-3 text-sm">
      <button className="text-xs text-neutral-500 underline" onClick={onBack}>
        ← Tất cả bill
      </button>
      <div>
        <p className="font-medium">
          {bill.merchant || "Bill"} · {vnd(bill.amount)}
        </p>
        <p className="text-xs text-neutral-500">
          {bill.created_by} gửi · {bill.payer === "fund" ? "quỹ trả" : `${bill.advanced_by} ứng tiền túi`} ·{" "}
          {bill.split === "items" ? "chia theo món" : "chia đều"}
          {bill.status === "cancelled" && " · đã hủy"}
        </p>
        {bill.receipt?.state && (
          <p className={`mt-1 text-xs ${bill.receipt.state === "fallback" ? "text-amber-700" : "text-neutral-600"}`}>
            {receiptLabel[bill.receipt.state]}
          </p>
        )}
        {bill.no_receipt_reason && <p className="mt-1 text-xs text-amber-700">Không hóa đơn: {bill.no_receipt_reason}</p>}
        {bill.duplicate_of && <p className="mt-1 text-xs text-rose-700">Có thể trùng với một bill khác đã gửi.</p>}
        {bill.status === "voting" && <p className="mt-1 text-xs text-sky-700">Đang chờ cả nhóm biểu quyết chi từ quỹ.</p>}
        {bill.contest && (
          <div className="mt-1 text-xs">
            {bill.status === "contested" ? (
              <p className="text-rose-700">Quá nửa nhóm phản đối: {bill.advanced_by} tự chịu khoản này, quỹ không tính.</p>
            ) : (
              <p className="text-amber-700">
                Khoản ứng vượt ngưỡng · {bill.contest.objections}/{bill.contest.eligible} người phản đối
                {bill.contest.open ? ` · hạn ${new Date(bill.contest.until_sim).toLocaleString("vi-VN", { hour: "2-digit", minute: "2-digit", day: "2-digit", month: "2-digit" })}` : " · đã hết hạn phản đối, giữ nguyên"}
              </p>
            )}
            {bill.contest.can_object && (
              <button
                className="mt-1 text-rose-700 underline"
                disabled={a.busy}
                onClick={() => a.run(async () => setBill(await bills.object(sandbox, as, id)), "Đã ghi phản đối của bạn")}
              >
                Phản đối
              </button>
            )}
            {bill.contest.objected && <p className="text-neutral-500">Bạn đã phản đối.</p>}
          </div>
        )}
      </div>
      {/* eslint-disable-next-line @next/next/no-img-element -- ảnh là blob URL tải kèm header xác thực, next/image không tối ưu được */}
      {img && <img src={img} alt="Ảnh bill" className="max-h-48 w-full rounded-lg object-contain bg-neutral-100" />}

      {!reading && !editing && (
        <>
          <div className="space-y-1">
            {bill.items.map((i) => (
              <div key={i.id} className="rounded-lg bg-neutral-50 p-2">
                <div className="flex justify-between gap-2">
                  <span>
                    {i.qty} × {i.name} <span className="text-[10px] text-neutral-500">{i.kind === "personal" ? "riêng" : "chung"}</span>
                  </span>
                  <span>{vnd(i.qty * i.price)}</span>
                </div>
                {(i.claimed_by.length > 0 || i.excluded.length > 0) && (
                  <p className="text-[11px] text-neutral-500">
                    {i.claimed_by.length > 0 && `của ${i.claimed_by.join(", ")}`}
                    {i.claimed_by.length > 0 && i.excluded.length > 0 && " · "}
                    {i.excluded.length > 0 && `không dùng: ${i.excluded.join(", ")}`}
                  </p>
                )}
                <div className="mt-1 flex gap-3 text-xs">
                  <button className={i.mine ? "font-medium text-emerald-700" : "underline"} disabled={a.busy} onClick={() => setMine(i.mine ? { clear: i.id } : { mine: i.id })}>
                    {i.mine && <Icon name="check" className="mr-0.5 inline h-3.5 w-3.5" />}
                    Của tôi
                  </button>
                  <button className={i.excluded_me ? "font-medium text-rose-700" : "underline"} disabled={a.busy} onClick={() => setMine(i.excluded_me ? { clear: i.id } : { skip: i.id })}>
                    {i.excluded_me && <Icon name="check" className="mr-0.5 inline h-3.5 w-3.5" />}
                    Không dùng
                  </button>
                </div>
              </div>
            ))}
            {(bill.vat > 0 || bill.service > 0 || bill.discount > 0) && (
              <p className="text-xs text-neutral-500">
                VAT {vnd(bill.vat)} · phí {vnd(bill.service)} · giảm {vnd(bill.discount)} (chia theo tỷ lệ tiền món)
              </p>
            )}
            {bill.items.length > 0 && (
              <p className="text-xs text-neutral-500">
                Tổng món + phần phụ {vnd(bill.items_total)}
                {bill.receipt_total !== null && ` · tổng in trên bill ${vnd(bill.receipt_total)}`}
              </p>
            )}
          </div>

          <div className="flex flex-wrap items-center gap-3 text-xs">
            <button className="underline" disabled={a.busy} onClick={() => setMine({ present: !bill.me_present })}>
              {bill.me_present ? "Tôi không có mặt" : "Tôi có mặt"}
            </button>
            {bill.can_edit && (
              <button className="underline" onClick={() => setEditing(true)}>
                Sửa món
              </button>
            )}
            {bill.can_cancel && (
              <button className="text-rose-700 underline" disabled={a.busy} onClick={() => a.run(() => bills.cancel(sandbox, as, id).then(refresh), "Đã hủy bill")}>
                Hủy bill
              </button>
            )}
          </div>

          <div className="rounded-xl border border-neutral-200 p-3">
            {"shares" in bill.result ? (
              <>
                <p className="text-xs text-neutral-500">Phần chia (tổng = {vnd(bill.amount)})</p>
                {bill.result.shares.map((s) => (
                  <p key={s.user_id} className="flex justify-between">
                    <span>{s.name}</span>
                    <span>{vnd(s.amount)}</span>
                  </p>
                ))}
              </>
            ) : (
              <>
                <p className="text-xs font-medium text-amber-800">Cần hỏi lại trước khi chốt</p>
                <ul className="mt-1 list-disc pl-4 text-xs">
                  {bill.result.questions.map((q) => (
                    <li key={q.text}>{q.text}</li>
                  ))}
                </ul>
              </>
            )}
            {bill.absent.length > 0 && (
              <p className="mt-2 text-[11px] text-neutral-500">Không có mặt: {bill.absent.map((x) => x.name).join(", ")}</p>
            )}
          </div>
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
      <ActionNote message={a.message} />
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

  return (
    <div className="space-y-2 rounded-xl border border-neutral-200 p-2 text-xs">
      <input className="input" value={merchant} onChange={(e) => setMerchant(e.target.value)} placeholder="Tên quán" aria-label="Tên quán" />
      {rows.map((r, i) => (
        <div key={i} className="flex gap-1">
          <input className="input flex-[3]" value={r.name} onChange={(e) => set(i, { name: e.target.value })} placeholder="Món" aria-label="Tên món" />
          <input className="input flex-1" type="number" min={1} max={99} value={r.qty} onChange={(e) => set(i, { qty: num(e.target.value) })} aria-label="Số lượng" />
          <input className="input flex-[2]" type="number" min={0} value={r.price} onChange={(e) => set(i, { price: num(e.target.value) })} aria-label="Đơn giá" />
          <select className="input flex-[2]" value={r.kind_guess} onChange={(e) => set(i, { kind_guess: e.target.value as ItemKind })} aria-label="Món chung hay riêng">
            <option value="shared">chung</option>
            <option value="personal">riêng</option>
          </select>
        </div>
      ))}
      <button className="underline" onClick={() => setRows((r) => [...r, { name: "", qty: 1, price: 0, kind_guess: "shared" }])}>
        + Thêm món
      </button>
      <div className="grid grid-cols-2 gap-1">
        {(["vat", "service", "discount"] as const).map((k) => (
          <label key={k}>
            {k === "vat" ? "VAT" : k === "service" ? "Phí phục vụ" : "Giảm giá"}
            <input className="input" type="number" min={0} value={extras[k]} onChange={(e) => setExtras((x) => ({ ...x, [k]: num(e.target.value) }))} />
          </label>
        ))}
        <label>
          Tổng in trên bill
          <input className="input" type="number" min={1} value={total} onChange={(e) => setTotal(num(e.target.value))} />
        </label>
      </div>
      <div className="flex gap-2">
        <button
          className="btn-primary"
          onClick={() => onSave({ merchant, total, extras, items: rows.filter((r) => r.name.trim()), date: null })}
        >
          Lưu
        </button>
        <button className="btn-ghost" onClick={onCancel}>
          Thôi
        </button>
      </div>
    </div>
  );
}
