"use client";

import { type ReactNode, useEffect, useRef, useState } from "react";

import { Icon } from "@/components/Icon";

/** Cỡ điện thoại thật (iPhone 14, điểm ảnh CSS). */
const PHONE_W = 390;
const PHONE_H = 844;

export type Role = "owner" | "co" | "member";

/** Nhãn vai trò trên đầu điện thoại (BL §5: chủ quỹ; đồng quản lý; thành viên). */
export const roleLabel: Record<Role, string> = {
  owner: "Chủ quỹ",
  co: "Đồng quản lý",
  member: "Thành viên",
};

/** Khung điện thoại: đầu (vai trò, quỹ, tên), thân cuộn được, thanh tab dưới đáy (`footer`). Luôn dựng đúng
 * 390×844 như điện thoại thật (03/12), màn hình thấp thì thu nhỏ cả máy cho vừa trang. */
export function Phone({
  title,
  subtitle,
  role,
  footer,
  banner,
  children,
}: {
  title?: string;
  subtitle: string;
  role?: Role;
  footer?: ReactNode;
  /** Thông báo kiểu điện thoại, nổi trên đỉnh màn hình. */
  banner?: ReactNode;
  children: ReactNode;
}) {
  const owner = role === "owner";
  // Dựng đúng cỡ máy thật rồi thu nhỏ cả máy (kể cả chữ) cho vừa chỗ trống, không kéo giãn hay bóp méo.
  const box = useRef<HTMLDivElement>(null);
  const [scale, setScale] = useState(1);
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const ro = new ResizeObserver(([e]) => {
      const { width, height } = e.contentRect;
      if (width > 0 && height > 0)
        setScale(Math.min(1, width / PHONE_W, height / PHONE_H));
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  return (
    <div ref={box} className="relative min-h-0 w-full flex-1">
      <section
        style={{
          width: PHONE_W,
          height: PHONE_H,
          transform: `translateX(-50%) scale(${scale})`,
          transformOrigin: "top center",
        }}
        className="absolute left-1/2 top-0 flex flex-col overflow-hidden rounded-[2.25rem] border-[10px] border-neutral-900 bg-neutral-50 text-neutral-900 shadow-2xl"
      >
        {banner && (
          <div className="notif-in absolute inset-x-2 top-2 z-30">{banner}</div>
        )}
        <header
          className={`${owner ? "bg-brand-900" : "bg-brand-600"} px-4 pb-3 pt-4 text-white`}
        >
          <div className="flex items-center gap-2 text-[11px] uppercase tracking-wide">
            <span
              className={`flex items-center gap-1 rounded-full px-2 py-0.5 font-semibold ${owner ? "bg-amber-400 text-neutral-900" : "bg-white/20"}`}
            >
              {owner && <Icon name="crown" className="h-3.5 w-3.5" />}
              {roleLabel[role ?? "member"]}
            </span>
            {title && <span className="truncate opacity-80">{title}</span>}
          </div>
          <div className="mt-2 flex items-center gap-2">
            <span className="grid h-8 w-8 place-items-center rounded-full bg-white/20 text-sm font-semibold">
              {subtitle.charAt(0)}
            </span>
            <p className="text-base font-semibold">{subtitle}</p>
          </div>
        </header>
        <main className="min-h-0 flex-1 overflow-y-auto p-4">{children}</main>
        {footer && (
          <footer className="border-t border-neutral-200 bg-white">
            {footer}
          </footer>
        )}
      </section>
    </div>
  );
}
