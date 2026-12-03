"use client";

import type { ReactNode } from "react";

import { Icon } from "@/components/Icon";
import type { FeedItem } from "@/lib/api";

/**
 * Tin nhắn nhóm dạng thẻ (quyết định 03/12): nhãn loại tin có icon + giờ, một tiêu đề đậm, các con số chính thành dòng
 * riêng (dự toán, mỗi người góp, vé đi / về), phần giải thích dài thu gọn sau "Xem thêm". Nút và trạng thái (FeedCard)
 * nằm dưới. Nội dung lấy đúng từ tin server gửi, chỉ tách ra để dễ đọc, không thêm số nào.
 */
export function MessageCard({
  item,
  children,
}: {
  item: FeedItem;
  children?: ReactNode;
}) {
  const [label, icon] = kindOf(item);
  const parsed = parse(item.text, item);
  return (
    <article
      className={`rounded-2xl border p-3 shadow-sm ${item.private ? "border-amber-200 bg-amber-50/60" : "border-neutral-100 bg-white"}`}
    >
      <header className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wide text-brand-700">
        <Icon name={icon} className="h-4 w-4 shrink-0" />
        <span className="truncate">{label}</span>
        {item.private && (
          <span className="rounded-full bg-amber-100 px-1.5 py-0.5 text-[10px] normal-case tracking-normal text-amber-800">
            Tin riêng
          </span>
        )}
        {item.status === "draft" && (
          <span className="rounded-full bg-neutral-100 px-1.5 py-0.5 text-[10px] normal-case tracking-normal text-neutral-600">
            Nháp
          </span>
        )}
        <time className="ml-auto shrink-0 font-normal normal-case tracking-normal text-neutral-400">
          {hhmm(item.created_at_sim)}
        </time>
      </header>
      <p className="mt-1.5 text-[15px] font-semibold leading-snug text-neutral-900">
        {parsed.title}
      </p>
      {parsed.facts.length > 0 && (
        <dl className="mt-2 grid grid-cols-[1fr_auto] gap-x-3 gap-y-1 text-[13px]">
          {parsed.facts.map(([k, v]) => (
            <div key={k} className="contents">
              <dt className="text-neutral-500">{k}</dt>
              <dd className="text-right font-semibold tabular-nums text-neutral-900">
                {v}
              </dd>
            </div>
          ))}
        </dl>
      )}
      {parsed.legs.length > 0 && (
        <ul className="mt-2 space-y-1">
          {parsed.legs.map((l) => (
            <li
              key={l.raw}
              className="flex items-center gap-2 rounded-xl bg-neutral-50 px-2.5 py-1.5 text-xs"
            >
              <Icon
                name={l.icon}
                className="h-4 w-4 shrink-0 text-neutral-500"
              />
              <span className="text-neutral-600">
                {l.leg}
                {l.date && ` ${l.date}`}
              </span>
              {l.times && (
                <span className="font-semibold tabular-nums">{l.times}</span>
              )}
              {l.price && (
                <span className="ml-auto tabular-nums text-neutral-700">
                  {l.price}
                </span>
              )}
            </li>
          ))}
        </ul>
      )}
      {parsed.more && (
        <details className="group mt-1.5 text-xs text-neutral-600">
          <summary className="cursor-pointer list-none font-medium text-brand-700 group-open:mb-1">
            <span className="group-open:hidden">Xem thêm</span>
            <span className="hidden group-open:inline">Thu gọn</span>
          </summary>
          <p className="whitespace-pre-line leading-relaxed">{parsed.more}</p>
        </details>
      )}
      {children}
    </article>
  );
}

const voteLabel: Record<string, [string, string]> = {
  plan: ["Biểu quyết kế hoạch", "vote"],
  buffer: ["Mức dự phòng", "shield"],
  package: ["Chọn gói", "sliders"],
  plan_change: ["Đổi kế hoạch", "sliders"],
  destination: ["Chọn điểm đến", "pin"],
  expense: ["Biểu quyết khoản chi", "receipt"],
  purchase: ["Biểu quyết mua", "ticket"],
  rebalance: ["Cách bù tiền", "scale"],
};

/** Nhãn + icon theo loại thẻ; tin không có thẻ thì đoán theo nội dung. */
export function kindOf(m: FeedItem): [string, string] {
  const c = m.card as { type?: string; subject?: string } | null;
  switch (c?.type) {
    case "vote":
      return voteLabel[c.subject ?? ""] ?? ["Biểu quyết", "vote"];
    case "vote_result":
      return ["Kết quả biểu quyết", "circle-check"];
    case "remind":
      return ["Nhắc góp quỹ", "bell"];
    case "trip_remind":
      return ["Nhắc giờ đi", "clock"];
    case "purchase_ready":
    case "purchased":
      return ["Mua vé", "ticket"];
    case "complaint":
      return ["Khiếu nại hoàn tiền", "receipt"];
    case "pact":
      return ["Giao kèo", "shield"];
    case "proposal":
      return ["Cần xác nhận", "info"];
    case "cash_confirm":
      return ["Tiền mặt", "wallet"];
    case "settlement":
      return ["Tất toán", "scale"];
    case "swipe_approve":
      return ["Quẹt thẻ quỹ", "wallet"];
    case "bill_confirm":
      return ["Xác nhận bill", "receipt"];
    case "bill":
    case "bill_duplicate":
      return ["Hóa đơn", "receipt"];
  }
  if (/ ứng [\d.]+đ/.test(m.text)) return ["Khoản ứng", "receipt"];
  if (/đã góp|góp quỹ/.test(m.text)) return ["Góp quỹ", "wallet"];
  return ["Thông báo", "bell"];
}

type Leg = {
  raw: string;
  leg: string;
  icon: string;
  date: string;
  times: string;
  price: string;
};

const MONEY = String.raw`[\d.]+đ`;

/** Tách tiêu đề, con số chính, các chặng đi / về và phần còn lại từ nội dung tin. */
function parse(text: string, m: FeedItem) {
  const lines = text.split("\n").map((l) => l.trim());
  const legs: Leg[] = lines
    .filter((l) => /^(Đi|Về):/.test(l))
    .map((raw) => {
      const leg = raw.startsWith("Đi") ? "Đi" : "Về";
      const date = raw.match(/ngày (\d{2}\/\d{2})/)?.[1] ?? "";
      const times = raw.match(/\d{2}:\d{2} → \d{2}:\d{2}/)?.[0] ?? "";
      const price =
        raw.match(new RegExp(`(${MONEY})(/người)?\\s*$`))?.[1] ?? "";
      const icon = /máy bay|Air|Airlines/i.test(raw)
        ? "plane"
        : /^(Đi|Về): Tàu/.test(raw)
          ? "train"
          : "bus";
      return { raw, leg, icon, date, times, price };
    });
  const body = lines.filter((l) => !/^(Đi|Về):/.test(l)).join(" ");

  const facts: [string, string][] = [];
  const base = body.match(new RegExp(`so với dự toán (${MONEY})`))?.[1];
  if (base) facts.push(["Dự toán gốc", base]);
  const total =
    !base && body.match(new RegExp(`[Dd]ự toán (?:mới )?(${MONEY})`))?.[1];
  if (total) facts.push(["Dự toán", total]);
  const monthly = body.match(
    new RegExp(`góp (${MONEY})/tháng trong (\\d+) tháng`),
  );
  const once = body.match(new RegExp(`góp 1 lần (${MONEY})`));
  if (monthly)
    facts.push(["Mỗi người góp", `${monthly[1]}/tháng × ${monthly[2]}`]);
  else if (once) facts.push(["Mỗi người góp", `${once[1]} · 1 lần`]);
  const objection = body.match(/có (\d+) giờ để phản đối/)?.[1];
  if (objection) facts.push(["Hạn phản đối", `${objection} giờ`]);
  const refund = body.match(new RegExp(`hoàn (${MONEY})`))?.[1];
  if (refund) facts.push(["Hoàn về quỹ", refund]);

  // Tiêu đề: câu đầu (cắt ở ":" nếu phần sau là số liệu), bỏ phần số đã thành dòng riêng.
  let title = body.split(/(?<=[.!?])\s/)[0] ?? body;
  const colon = title.indexOf(": ");
  if (colon > 0 && colon < 70 && (facts.length > 0 || legs.length > 0))
    title = title.slice(0, colon);
  title = title
    .replace(new RegExp(` so với dự toán ${MONEY}`), "")
    .replace(/^Quỹ nên /, "Quỹ ");
  const c = m.card as { type?: string; subject?: string } | null;
  if (c?.type === "vote" && c.subject === "plan")
    title = title.replace(/^Kế hoạch /, "");
  title = title.replace(/[.:]$/, "");

  // Phần còn lại: cả tin khi tin dài hoặc đã tách số (để không mất chữ nào), không thì không cần.
  const rest = body.slice((body.split(/(?<=[.!?])\s/)[0] ?? "").length).trim();
  // Câu nhắc ngắn ("Cả nhóm vote nhé!", "Cả nhóm chọn mức dự phòng:") không cần mở thêm.
  const more = rest.length >= 40 ? rest : "";
  return { title, facts, legs, more };
}

function hhmm(iso: string): string {
  const d = new Date(iso);
  return Number.isNaN(d.getTime())
    ? ""
    : d.toLocaleTimeString("vi-VN", {
        hour: "2-digit",
        minute: "2-digit",
        timeZone: "Asia/Ho_Chi_Minh",
      });
}
