"use client";

import { FormEvent, useState } from "react";

import { FeedCard } from "@/components/FeedCard";
import { TripMap } from "@/components/TripMap";
import { dateVn, Fund, funds, Sandbox, TripPlan, vnd } from "@/lib/api";
import { ActionNote, useAction } from "@/lib/useAction";

const voteLabel: Record<string, string> = {
  open: "đang mở",
  passed: "đã thông qua",
  rejected: "không thông qua",
  owner_decides: "hòa, chủ quỹ quyết",
};

const phaseLabel: Record<string, string> = {
  kickoff: "lên kèo",
  planning: "kế hoạch",
  collecting: "tích lũy",
  pre_trip: "trước chuyến",
  traveling: "đang đi",
  settling: "tất toán",
  closed: "đã đóng",
};

/** Pha kế tiếp chủ quỹ chuyển tay được (POST /trips/:id/phase), kèm chữ trên nút. */
const nextPhase: Record<string, [string, string]> = {
  collecting: ["pre_trip", "Chốt tiền, chuẩn bị đi"],
  pre_trip: ["traveling", "Bắt đầu chuyến đi"],
  traveling: ["settling", "Kết thúc chuyến đi"],
};

/** Màn Kế hoạch + Du lịch (TS §8): lịch trình, dự toán "ước tính", vote, bản đồ, giao kèo. */
export function PlanView({ plan, fund, sandbox, as }: { plan: TripPlan; fund: Fund | null; sandbox: Sandbox; as: string }) {
  const { run: act, message } = useAction();

  return (
    <div className="space-y-4 text-sm">
      <div>
        <p className="font-medium">
          {plan.destination} · {plan.days} ngày · {plan.people} người
        </p>
        {plan.depart_sim && <p className="text-xs text-neutral-500">Đi ngày {dateVn(plan.depart_sim)}</p>}
        <p className="text-xs text-neutral-500">Pha: {phaseLabel[plan.phase] ?? plan.phase}</p>
        {fund?.my_role === "owner" && nextPhase[plan.phase] && (
          <button
            className="btn-ghost mt-1"
            onClick={() => act(() => funds.setPhase(sandbox, as, plan.fund_id, nextPhase[plan.phase][0]), "Đã chuyển pha")}
          >
            {nextPhase[plan.phase][1]}
          </button>
        )}
      </div>

      <TripMap origin={plan.origin} destination={plan.destination} collected={fund?.collected ?? 0} total={plan.total} waiting={fund?.waiting ?? false} />

      {plan.plan_days && (
        <ol className="space-y-2">
          {plan.plan_days.map((d) => (
            <li key={d.title}>
              <p className="font-medium">{d.title}</p>
              <p className="text-xs text-neutral-600">{d.activities.join(" · ")}</p>
            </li>
          ))}
        </ol>
      )}

      <table className="w-full text-xs">
        <thead>
          <tr className="text-left text-neutral-500">
            <th className="py-1 font-normal">Hạng mục</th>
            <th className="py-1 text-right font-normal">Ước tính</th>
          </tr>
        </thead>
        <tbody>
          {plan.items.map((i) => (
            <tr key={i.id} className="border-t border-neutral-100">
              <td className="py-1">
                {i.name}
                {i.status === "purchased" ? (
                  <span className="ml-1 rounded bg-emerald-100 px-1 text-[10px] text-emerald-800">đã mua</span>
                ) : (
                  i.bookable && <span className="ml-1 rounded bg-sky-100 px-1 text-[10px] text-sky-800">đặt được trong ví</span>
                )}
              </td>
              <td className="py-1 text-right">
                {vnd(i.est_amount)}
                {plan.can_edit && i.category !== "buffer" && (
                  <button
                    className="ml-2 text-neutral-400 hover:text-rose-600"
                    aria-label={`Bỏ ${i.name}`}
                    onClick={() => act(() => funds.planChange(sandbox, as, plan.fund_id, { remove: [i.id] }), "Đã bỏ, cả nhóm vote lại")}
                  >
                    ✕
                  </button>
                )}
              </td>
            </tr>
          ))}
          <tr className="border-t border-neutral-300 font-semibold">
            <td className="py-1">Tổng (ước tính, giá giả lập)</td>
            <td className="py-1 text-right">{vnd(plan.total)}</td>
          </tr>
        </tbody>
      </table>
      {plan.monthly_amount && (
        <p>
          Mỗi người góp <span className="font-semibold">{vnd(plan.monthly_amount)}</span>/tháng
        </p>
      )}

      {plan.can_edit && <PlanEditor plan={plan} sandbox={sandbox} as={as} />}

      {plan.vote && (
        <div className="rounded-xl border border-neutral-200 p-3">
          <p className="text-xs text-neutral-500">
            Vote kế hoạch: {voteLabel[plan.vote.status] ?? plan.vote.status} · {plan.vote.yes} đồng ý · {plan.vote.no} không
          </p>
          {plan.vote.status === "open" && (
            <div className="mt-2 flex items-center gap-2">
              <button className="btn-primary" onClick={() => act(() => funds.ballot(sandbox, as, plan.vote!.vote_id, "yes"), "Đã bầu Đồng ý")}>
                Đồng ý
              </button>
              <button className="btn-ghost" onClick={() => act(() => funds.ballot(sandbox, as, plan.vote!.vote_id, "no"), "Đã bầu Không")}>
                Không
              </button>
              {plan.vote.my_choice && (
                <span className="text-xs text-neutral-500">Bạn: {plan.vote.my_choice === "yes" ? "Đồng ý" : "Không"}</span>
              )}
            </div>
          )}
        </div>
      )}

      {plan.pact && (
        <div className="rounded-xl bg-neutral-50 p-3 text-xs">
          <p className="font-medium">Giao kèo · {plan.pact_accepted}/{plan.people} người đã vào kèo</p>
          <ul className="mt-1 list-disc pl-4 text-neutral-700">
            <li>
              Góp {vnd(plan.pact.monthly_amount)}/tháng vào ngày {plan.pact.collect_day}, {plan.pact.months} tháng; chốt tiền{" "}
              {dateVn(plan.pact.lock_sim)}
            </li>
            {plan.pact.leave.map((l) => (
              <li key={l}>{l}</li>
            ))}
            <li>{plan.pact.late}</li>
            <li>{plan.pact.amend}</li>
          </ul>
          {plan.pact_accepted_by_me ? (
            <p className="mt-2 text-emerald-700">Bạn đã vào kèo</p>
          ) : (
            <button className="btn-primary mt-2" onClick={() => act(() => funds.acceptPact(sandbox, as, plan.fund_id), "Bạn đã vào kèo")}>
              Tôi đồng ý giao kèo
            </button>
          )}
          {fund && fund.my_role !== "owner" && ["collecting", "pre_trip"].includes(plan.phase) && (
            <button
              className="btn-ghost mt-2 block"
              onClick={() => act(() => funds.leave(sandbox, as, plan.fund_id), "Đã tính số hoàn. Xem thẻ xác nhận trong tab Chat.")}
            >
              Tôi không đi nữa
            </button>
          )}
        </div>
      )}
      <ActionNote message={message} />
    </div>
  );
}

const categoryLabel: Record<string, string> = { activity: "Vui chơi", food: "Ăn uống", transport: "Đi lại", stay: "Chỗ ở" };

/** Chủ kèo sửa kế hoạch khi nhóm đang vote (TS §5 `plan.edit`): nhắn câu → thẻ xác nhận; hoặc thêm tay. Sửa xong cả nhóm vote lại. */
function PlanEditor({ plan, sandbox, as }: { plan: TripPlan; sandbox: Sandbox; as: string }) {
  const a = useAction();
  const [text, setText] = useState("");
  const [reply, setReply] = useState<string | null>(null);
  const [proposal, setProposal] = useState<string | null>(null);
  const [picked, setPick] = useState("0");
  // Danh sách thêm được đổi sau mỗi lần sửa: lựa chọn cũ không còn thì quay về dòng đầu.
  const pick = picked === "custom" || plan.addable[Number(picked)] ? picked : plan.addable.length ? "0" : "custom";

  const ask = async (e: FormEvent) => {
    e.preventDefault();
    const t = text.trim();
    if (!t) return;
    await a.run(async () => {
      const r = await funds.planEdit(sandbox, as, plan.fund_id, t);
      setReply(r.reply.type ? r.reply.text : null);
      setProposal(r.reply.type === "plan_edit" ? r.reply.proposal_id : null);
      setText("");
    }, "Đã gửi");
  };

  const add = (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const d = new FormData(e.currentTarget);
    const pick = String(d.get("pick") ?? "");
    const target = e.currentTarget;
    let change;
    if (pick === "custom") {
      const amount = Number(d.get("amount"));
      change = { add: [{ name: String(d.get("name") ?? "").trim(), category: String(d.get("category")), amount }] };
    } else {
      const x = plan.addable[Number(pick)];
      if (!x) return;
      change = { add: [x.catalog_id ? { catalog_id: x.catalog_id } : { category: x.category }] };
    }
    a.run(async () => {
      await funds.planChange(sandbox, as, plan.fund_id, change);
      target.reset();
    }, "Đã thêm, cả nhóm vote lại");
  };

  return (
    <div className="space-y-2 rounded-xl border border-neutral-200 p-3">
      <p className="text-xs font-medium">Sửa kế hoạch (cả nhóm sẽ vote lại)</p>
      <form onSubmit={ask} className="flex gap-2">
        <input
          className="input"
          value={text}
          onChange={(e) => setText(e.target.value)}
          placeholder="Vd: bỏ vé tham quan, thêm BBQ 1,5tr"
          aria-label="Nhắn sửa kế hoạch"
        />
        <button className="btn-primary shrink-0" disabled={a.busy}>
          Gửi
        </button>
      </form>
      {reply && <p className="text-xs text-neutral-700">{reply}</p>}
      {proposal && (
        <div className="rounded-lg bg-sky-50 p-2">
          <FeedCard key={proposal} card={{ type: "proposal", proposal_id: proposal, intent: "edit_plan" }} sandbox={sandbox} as={as} />
        </div>
      )}
      <form onSubmit={add} className="space-y-2">
        <select name="pick" className="input" value={pick} onChange={(e) => setPick(e.target.value)} aria-label="Thêm hạng mục">
          {plan.addable.map((x, i) => (
            <option key={x.catalog_id ?? x.category} value={i}>
              {x.name} · {vnd(x.est_amount)}
            </option>
          ))}
          <option value="custom">Hạng mục khác (tự ghi số tiền)</option>
        </select>
        {pick === "custom" && (
          <div className="flex gap-2">
            <input name="name" className="input" placeholder="Tên, vd BBQ" required maxLength={100} aria-label="Tên hạng mục" />
            <select name="category" className="input" defaultValue="activity" aria-label="Loại">
              {Object.entries(categoryLabel).map(([k, v]) => (
                <option key={k} value={k}>
                  {v}
                </option>
              ))}
            </select>
            <input name="amount" type="number" min={1000} className="input" placeholder="Cả nhóm" required aria-label="Số tiền cả nhóm" />
          </div>
        )}
        <button className="btn-ghost" disabled={a.busy}>
          Thêm vào kế hoạch
        </button>
      </form>
      <ActionNote message={a.message} />
    </div>
  );
}
