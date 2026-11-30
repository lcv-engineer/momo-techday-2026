"use client";

import { useState } from "react";

import { AgentReply, funds, Sandbox, vnd } from "@/lib/api";
import { ActionNote, useAction } from "@/lib/useAction";

type Confirm = Extract<AgentReply, { type: "kickoff_confirm" }>;

/**
 * Agent hỏi lại khi lên kèo: số người trong câu khác số người trong nhóm → chọn ai đi;
 * budget không rõ cho ai → chọn "cả nhóm" hay "mỗi người". Bấm xong gọi thẳng `POST /trips`, không qua Router.
 */
export function KickoffConfirm({
  reply,
  sandbox,
  as,
  onCreated,
}: {
  reply: Confirm;
  sandbox: Sandbox;
  as: string;
  onCreated: (fundId: string) => void;
}) {
  const [picked, setPicked] = useState<string[]>(reply.members.map((m) => m.id));
  const [scope, setScope] = useState(reply.budget_scope);
  const a = useAction();

  const toggle = (id: string) =>
    setPicked((p) => (id === as ? p : p.includes(id) ? p.filter((x) => x !== id) : [...p, id]));

  const submit = () =>
    a.run(async () => {
      const r = (await funds.kickoff(sandbox, as, {
        ...reply.form,
        split_mode: reply.form.split_mode ?? undefined,
        budget_per_person: scope === "per_person" ? reply.budget : undefined,
        budget_total: scope === "total" ? reply.budget : undefined,
        member_ids: reply.ask_people ? picked : [],
      })) as { fund_id: string };
      onCreated(r.fund_id);
      return r;
    }, "Đã lên kế hoạch. Cả nhóm vote ở tab Kế hoạch nhé.");

  return (
    <div className="space-y-2 rounded-xl border border-neutral-200 p-2 text-sm">
      {reply.ask_people && (
        <div>
          <p className="text-xs font-medium">Ai đi chuyến này?</p>
          {reply.members.map((m) => (
            <label key={m.id} className="flex items-center gap-2">
              <input type="checkbox" checked={picked.includes(m.id)} disabled={m.id === as} onChange={() => toggle(m.id)} />
              {m.name}
              {m.id === as && " (bạn)"}
            </label>
          ))}
        </div>
      )}
      {reply.budget_scope === null && (
        <div>
          <p className="text-xs font-medium">Budget {vnd(reply.budget)} là:</p>
          <div className="mt-1 flex gap-2">
            <button className={scope === "total" ? "btn-primary" : "btn-ghost"} onClick={() => setScope("total")}>
              Cho cả nhóm
            </button>
            <button className={scope === "per_person" ? "btn-primary" : "btn-ghost"} onClick={() => setScope("per_person")}>
              Mỗi người
            </button>
          </div>
        </div>
      )}
      <button className="btn-primary w-full" disabled={a.busy || scope === null || picked.length === 0} onClick={submit}>
        Lên kế hoạch cho {reply.ask_people ? picked.length : reply.members.length} người
      </button>
      <ActionNote message={a.message} />
    </div>
  );
}
