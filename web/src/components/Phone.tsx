import type { ReactNode } from "react";

import { Icon } from "@/components/Icon";

export type Role = "owner" | "co" | "member";

/** Nhãn vai trò trên đầu điện thoại (BL §5: chủ quỹ; đồng quản lý; thành viên). */
export const roleLabel: Record<Role, string> = { owner: "Chủ quỹ", co: "Đồng quản lý", member: "Thành viên" };

/** Khung điện thoại: đầu (vai trò, quỹ, tên), thân cuộn được, thanh tab dưới đáy (`footer`). */
export function Phone({
  title,
  subtitle,
  role,
  footer,
  children,
}: {
  title?: string;
  subtitle: string;
  role?: Role;
  footer?: ReactNode;
  children: ReactNode;
}) {
  const owner = role === "owner";
  return (
    <section className="flex min-h-0 w-full max-w-[390px] flex-1 flex-col overflow-hidden rounded-[2.25rem] border-[10px] border-neutral-900 bg-neutral-50 text-neutral-900 shadow-2xl">
      <header className={`${owner ? "bg-brand-900" : "bg-brand-600"} px-4 pb-3 pt-4 text-white`}>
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
          <span className="grid h-8 w-8 place-items-center rounded-full bg-white/20 text-sm font-semibold">{subtitle.charAt(0)}</span>
          <p className="text-base font-semibold">{subtitle}</p>
        </div>
      </header>
      <main className="min-h-0 flex-1 overflow-y-auto p-4">{children}</main>
      {footer && <footer className="border-t border-neutral-200 bg-white">{footer}</footer>}
    </section>
  );
}
