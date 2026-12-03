import { Fund, TripPlan } from "@/lib/api";

/**
 * Quỹ chuyến chưa lập (03/12): vì sao chưa ai phải góp. Kế hoạch qua rồi vẫn còn phiếu mức dự phòng, rồi chủ quỹ xác
 * nhận lập quỹ; trước đó màn Quỹ / Quản lý từng ghi "Mọi người đã góp đủ" vì chưa ai có khoản phải góp.
 * Trả null khi quỹ đã lập.
 */
export function fundWait(
  fund: Fund | null | undefined,
  plan: TripPlan | null | undefined,
): string | null {
  if (!fund || fund.status !== "draft") return null;
  if (plan?.vote?.status === "open")
    return `Nhóm đang biểu quyết kế hoạch (${plan.vote.yes + plan.vote.no}/${plan.people} người đã bầu). Kế hoạch qua và chọn xong mức dự phòng thì mới lập quỹ, lúc đó mỗi người mới có số tiền cần góp.`;
  const b = plan?.buffer_vote;
  if (b?.status === "open") {
    const cast = b.options.reduce((s, o) => s + o.count, 0);
    const left = Math.max(plan!.people - cast, 0);
    return `Kế hoạch đã thông qua. Còn chờ ${left} người chọn mức dự phòng (tab Kế hoạch). Chọn xong, chủ quỹ xác nhận lập quỹ thì mỗi người mới có số tiền cần góp và nút góp.`;
  }
  if (b?.status === "owner_decides")
    return "Kế hoạch đã thông qua, mức dự phòng bầu hòa phiếu: chờ chủ quỹ chọn một mức rồi xác nhận lập quỹ (tab Quản lý). Sau đó mỗi người có số tiền cần góp và nút góp.";
  return "Kế hoạch và mức dự phòng đã xong. Chờ chủ quỹ xác nhận lập quỹ (tab Quản lý), sau đó mỗi người có số tiền cần góp và nút góp.";
}
