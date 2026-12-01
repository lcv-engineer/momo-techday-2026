import type { ReactNode } from "react";

export type Role = "owner" | "co" | "member";

/** Nhãn vai trò trên đầu điện thoại (BL §5: chủ quỹ; đồng quản lý; thành viên). */
const roleLabel: Record<Role, string> = { owner: "Chủ quỹ", co: "Đồng quản lý", member: "Thành viên" };

export function Phone({
  title,
  subtitle,
  role,
  children,
}: {
  title?: string;
  subtitle: string;
  role?: Role;
  children: ReactNode;
}) {
  const owner = role === "owner";
  return (
    <section className="flex w-full max-w-[380px] flex-col overflow-hidden rounded-[2rem] border-8 border-neutral-900 bg-white text-neutral-900 shadow-xl">
      <header className={`${owner ? "bg-brand-900" : "bg-brand-600"} px-4 py-3 text-white`}>
        <p className="flex items-center gap-2 text-xs uppercase tracking-wide">
          <span className={`rounded px-1.5 py-0.5 font-semibold ${owner ? "bg-amber-400 text-neutral-900" : "bg-white/20"}`}>
            {owner && "★ "}
            {roleLabel[role ?? "member"]}
          </span>
          {title && <span className="truncate opacity-80">{title}</span>}
        </p>
        <p className="mt-1 text-base font-semibold">{subtitle}</p>
      </header>
      <div className="h-[560px] overflow-y-auto p-4">{children}</div>
    </section>
  );
}
