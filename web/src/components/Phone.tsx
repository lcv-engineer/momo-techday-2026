import type { ReactNode } from "react";

export function Phone({ title, subtitle, children }: { title: string; subtitle: string; children: ReactNode }) {
  return (
    <section className="flex w-full max-w-[380px] flex-col overflow-hidden rounded-[2rem] border-8 border-neutral-900 bg-white text-neutral-900 shadow-xl">
      <header className="bg-rose-600 px-4 py-3 text-white">
        <p className="text-xs uppercase tracking-wide opacity-80">{title}</p>
        <p className="text-base font-semibold">{subtitle}</p>
      </header>
      <div className="h-[560px] overflow-y-auto p-4">{children}</div>
    </section>
  );
}
