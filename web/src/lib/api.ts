export const API_URL =
  process.env.NEXT_PUBLIC_API_URL ?? "http://localhost:8080";

export type SeededUser = {
  id: string;
  name: string;
  role: "member";
  account_number: string;
};
export type Sandbox = {
  token: string;
  session_id: string;
  users: SeededUser[];
};

export type Tx = {
  id: string;
  from: string;
  to: string;
  amount: number;
  memo: string;
  kind: "transfer";
  at: string;
  outgoing: boolean;
};
export type InboxItem = {
  id: string;
  from: string | null;
  channel: string;
  text: string;
  at: string;
};
export type Me = {
  user_id: string;
  name: string;
  account_number: string;
  balance: number;
  now_sim: string;
  transactions: Tx[];
  inbox: InboxItem[];
};
export class ApiError extends Error {
  constructor(
    public status: number,
    message: string,
  ) {
    super(message);
  }
}

async function call<T>(
  path: string,
  init: RequestInit & { sandbox?: Sandbox; as?: string } = {},
): Promise<T> {
  const headers: Record<string, string> = {
    "Content-Type": "application/json",
  };
  if (init.sandbox) headers["Authorization"] = `Bearer ${init.sandbox.token}`;
  if (init.as) headers["X-Acting-User"] = init.as;
  const res = await fetch(`${API_URL}${path}`, { ...init, headers });
  const body = await res.json().catch(() => ({}));
  if (!res.ok) throw new ApiError(res.status, body.error ?? res.statusText);
  return body as T;
}

export const api = {
  /** `ownerOnly`: nhóm mới chỉ có chủ quỹ (An), chủ quỹ tự thêm từng người (demo, quyết định 02/12). */
  createSandbox: (ownerOnly = false) =>
    call<Sandbox>("/sandbox", {
      method: "POST",
      body: JSON.stringify(ownerOnly ? { group: "owner_only" } : {}),
    }),
  /** Nhóm: thành viên, danh bạ chưa vào nhóm, vai trò của mình; chủ quỹ thấy thêm đề xuất của thành viên. */
  group: (sb: Sandbox, as: string) =>
    call<Group>("/group", { sandbox: sb, as }),
  addMember: (sb: Sandbox, as: string, userId: string) =>
    call<{ user_id: string; name: string }>("/group/members", {
      method: "POST",
      sandbox: sb,
      as,
      body: JSON.stringify({ user_id: userId }),
    }),
  me: (sb: Sandbox, as: string) => call<Me>("/me", { sandbox: sb, as }),
  transfer: (
    sb: Sandbox,
    as: string,
    body: { to_account_number: string; amount: number; memo: string },
  ) =>
    call<{ transaction_id: string; balance: number }>("/transfers", {
      method: "POST",
      sandbox: sb,
      as,
      body: JSON.stringify({ ...body, idempotency_key: crypto.randomUUID() }),
    }),
  /** Bảng điều khiển demo: giả lập sự cố với một món đã mua; agent tự khiếu nại, hoàn tiền về quỹ. */
  incident: (
    sb: Sandbox,
    as: string,
    planItemId: string,
    incident: "cancelled" | "delayed" | "closed",
  ) =>
    call<{ code: string; resolves_in_hours: number }>("/sandbox/incident", {
      method: "POST",
      sandbox: sb,
      as,
      body: JSON.stringify({ plan_item_id: planItemId, incident }),
    }),
  advanceClock: (sb: Sandbox, hours: number) =>
    call<{ now_sim: string }>("/sandbox/clock", {
      method: "POST",
      sandbox: sb,
      body: JSON.stringify({ hours }),
    }),
};

export type FundSummary = {
  id: string;
  title: string;
  kind: "one_off" | "trip" | "family" | "birthday";
  status: string;
  is_owner: boolean;
  created_at_sim: string;
};

export type Card =
  /** Nhắc giờ đi (03/12): máy hiện banner thông báo như điện thoại. */
  | { type: "trip_remind"; plan_item_id: string; depart_at: string }
  | {
      type: "vote";
      vote_id: string;
      subject: string;
      closes_at_sim: string;
      options?: VoteOption[] | null;
    }
  | { type: "vote_result"; vote_id: string; subject: string; status: string }
  | { type: "proposal"; proposal_id: string; intent: string }
  | {
      type: "purchase_ready";
      plan_item_id: string;
      name: string;
      amount: number;
    }
  | { type: "purchased"; plan_item_id: string; name: string; amount: number }
  | { type: "pact"; fund_id: string; destination: string; pact: Pact }
  | {
      type: "remind";
      obligation_id: string;
      remaining: number;
      due_at_sim: string;
      installment?: boolean;
      actions?: ("pay" | "need_time")[];
    }
  | { type: "cash_confirm"; payment_id: string; amount: number }
  | { type: "cash_disputed"; payment_id: string; amount: number }
  | {
      type: "unclear_payment";
      payment_id: string;
      amount: number;
      memo: string;
      payer_name: string;
    }
  | { type: "fund_open"; fund_id: string }
  | { type: "bill"; expense_id: string }
  | { type: "bill_confirm"; expense_id: string }
  | { type: "bill_duplicate"; expense_id: string; duplicate_of: string }
  | { type: "settlement"; fund_id: string }
  | { type: "swipe_approve"; expense_id: string; by: string; until: string }
  | { type: "allowance"; per_person: number; days_left: number };

export type FeedItem = {
  id: string;
  private: boolean;
  text: string;
  card: Card | null;
  status: "sent" | "draft";
  created_at_sim: string;
  /** Thẻ chủ quỹ cần xử lý (proposal còn chờ, hạng mục chưa mua): true; thẻ khác: null. */
  open?: boolean | null;
  /** Thẻ biểu quyết: trạng thái hiện tại của phiếu; thẻ khác: null. */
  vote_state?: VoteState | null;
  /** Thẻ yêu cầu chủ quỹ xác nhận: trạng thái hiện tại; thẻ khác: null. */
  proposal_status?: "pending" | "confirmed" | "cancelled" | null;
  /** Thẻ mua: lý do không còn mua được theo dòng thời gian chuyến (vé chiều đi khi đã khởi hành...); còn mua: null. */
  blocked?: string | null;
};

export type VoteState = {
  status: "open" | "passed" | "rejected" | "owner_decides" | "cancelled";
  /** Phiếu nhiều phương án: key phương án thắng. */
  result: string | null;
  yes: number;
  no: number;
  total: number;
  my_choice: string | null;
};

/** Một vé điện tử của tôi (giả lập): mã đặt chỗ chung của món, ghế / phòng riêng. */
export type MyTicket = {
  id: string;
  plan_item_id: string;
  kind: string;
  title: string;
  booking_code: string;
  seat: string | null;
  valid_on: string | null;
  status: "valid" | "refunded";
  complaint: { code: string; status: "filed" | "refunded" } | null;
};

export type Pact = {
  monthly_amount: number;
  collect_day: number;
  months: number;
  /** Đi gần: góp 1 lần đúng hạn chốt (quyết định 03/12). */
  one_time?: boolean;
  lock_sim: string;
  depart_sim: string;
  leave: string[];
  late: string;
  amend: string;
};

export type ObligationStatus =
  "unpaid" | "partial" | "in_progress" | "paid" | "over";

export type Fund = {
  id: string;
  title: string;
  occasion: string;
  status: string;
  deadline_sim: string | null;
  my_role: "owner" | "co" | "member";
  balance: number;
  target: number;
  collected: number;
  waiting: boolean;
  paid: string[];
  in_progress: string[];
  cash_pending: { payment_id: string; name: string; amount: number }[];
  cash_held: number;
  mine: {
    obligation_id: string;
    amount_due: number;
    paid: number;
    status: ObligationStatus;
    credit: number;
    pay_code: string;
    arrangement: "installment" | "deferred" | null;
    installments?: { amount: number; due_at_sim: string }[];
    next_installment?: { amount: number; due_at_sim: string } | null;
  } | null;
  unpaid?: {
    obligation_id: string;
    name: string;
    status: ObligationStatus;
    remaining: number;
  }[];
  unclear?: {
    payment_id: string;
    amount: number;
    memo: string;
    payer_name: string;
    ai_matched_to: string | null;
  }[];
};

export type TripPlan = {
  fund_id: string;
  status: string;
  phase: string;
  origin: string;
  destination: string;
  people: number;
  days: number;
  budget_per_person: number;
  depart_sim: string | null;
  monthly_amount: number | null;
  /** Số kỳ góp; 1 = góp 1 lần (đi gần, 03/12). */
  pay_months?: number;
  plan_days: PlanDay[] | null;
  total: number;
  items: {
    id: string;
    category: string;
    name: string;
    est_amount: number;
    bookable: boolean;
    status: "planned" | "purchased" | "cancelled";
  }[];
  vote: {
    vote_id: string;
    status: string;
    closes_at_sim: string;
    yes: number;
    no: number;
    my_choice: string | null;
  } | null;
  /** Đổi budget (02/12): phiếu chọn 1 trong 3 gói; gói thắng là kế hoạch (không có phiếu đồng ý / không). */
  package_vote: {
    vote_id: string;
    status: string;
    result: string | null;
    options: {
      key: string;
      tier: number;
      name: string;
      label: string;
      total: number;
      per_person: number;
      fits: boolean;
      recommended: boolean;
      count: number;
    }[];
    my_choice: string | null;
  } | null;
  /** Vé đi lại đã chọn (lịch chuyến): ngày, giờ đi/đến (phút, có thể ≥ 1440 = hôm sau), giá/người, tổng, trạng thái. */
  tickets: {
    direction: "out" | "back";
    kind: "bus" | "flight" | "train";
    name: string;
    date_sim: string | null;
    depart_min: number;
    arrive_min: number;
    price: number;
    amount: number;
    status: "planned" | "purchased" | "cancelled";
  }[];
  /** Phiếu chọn mức dự phòng (02/12), mở cùng phiếu kế hoạch. */
  buffer_vote: {
    vote_id: string;
    status: string;
    result: string | null;
    options: { key: string; pct: number; label: string; count: number }[];
    my_choice: string | null;
  } | null;
  pact: Pact | null;
  pact_accepted: number;
  pact_accepted_by_me: boolean;
  /** Nhóm đang vote kế hoạch: ai cũng nhắn agent để đổi (quyết định 02/12). */
  can_edit: boolean;
  /** Phiếu đổi kế hoạch đang mở. */
  changes: {
    vote_id: string;
    summary: string;
    by: string;
    yes: number;
    no: number;
    my_choice: string | null;
  }[];
};

/** Một ngày trong lịch trình; `stops` là điểm tham quan đã xếp giờ (kế hoạch cũ không có). */
export type PlanDay = {
  title: string;
  /** Hoạt động có giờ gợi ý (02/12); kế hoạch cũ là chuỗi không có giờ. */
  activities: (string | { time: string; end?: string; title: string })[];
  stops?: {
    catalog_id: string;
    name: string;
    area: string | null;
    price: number;
    duration_min: number;
    start: string;
    end: string;
    media?: SightMedia | null;
  }[];
};

/** Một điểm tham quan trong thẻ đổi điểm. */
export type SightOption = {
  id: string;
  name: string;
  price: number;
  duration_min: number | null;
  area: string | null;
  media?: SightMedia | null;
};

/** Ảnh Wikimedia Commons (tác giả, giấy phép, trang ảnh) và 1–2 câu giới thiệu từ Wikipedia (migration 0025). */
export type SightMedia = {
  image?: string;
  image_page?: string;
  credit?: string;
  license?: string;
  blurb?: string;
  info_url?: string;
};

export type AgentReply =
  | {
      /** Agent đổi budget trên thẻ đề xuất đang mở (câu nói budget mới). */
      type: "card_budget";
      text: string;
      budget: number;
      budget_scope: "per_person" | "total";
    }
  | {
      type: "form";
      text: string;
      forms: string[];
      /** Hỏi lại 2 lần vẫn thiếu: phần agent đã biết, điền sẵn vào form lên kèo. */
      prefill?: {
        destination: string | null;
        days: number | null;
        depart_in_months: number | null;
        budget: number | null;
        budget_scope: "per_person" | "total" | null;
      };
    }
  | { type: "ask"; text: string; missing: string[] }
  | { type: "text"; text: string }
  /** Điểm đến chưa có dữ liệu: agent Tra cứu đang tra ở nền; xong thì gửi lại `form` qua `funds.kickoff`. */
  | {
      type: "researching";
      text: string;
      destination: string;
      origin: string;
      form: KickoffForm;
    }
  | {
      type: "bill_ask";
      text: string;
      bills: { expense_id: string; merchant: string }[];
    }
  | {
      type: "bill_exception";
      text: string;
      proposal_id: string;
      expense_id: string;
      card: { merchant: string; change: string; result: string };
    }
  /** "mua vé" của chủ quỹ: hiện danh sách tick chọn của quỹ `fund_id`. */
  | { type: "booking_list"; text: string; fund_id: string }
  | { type: "need_time"; text: string; obligation_id: string }
  /** Đổi một điểm trong lịch trình (03/12): điểm cũ (`from_id`, null = cho chọn) và các điểm thay. */
  | {
      type: "sight_change";
      text: string;
      fund_id: string;
      destination: string;
      from_id: string | null;
      to_id: string | null;
      stops: SightOption[];
      options: SightOption[];
    }
  /** Nhắn đổi vé: agent hỏi lại đổi sang loại nào, kèm lịch chuyến đi / về theo từng loại. */
  | {
      type: "transport_change";
      text: string;
      fund_id: string;
      current: string | null;
      wanted: string | null;
      people: number;
      kinds: { kind: Trip["kind"]; label: string; out: Trip[]; back: Trip[] }[];
    }
  | {
      type: "plan_edit";
      text: string;
      proposal_id: string;
      fund_id: string;
      card: {
        removed: string[];
        added: { name: string; amount: number }[];
        old_total: number;
        total: number;
        monthly_amount: number;
        months: number;
      };
    }
  | {
      type: "kickoff_confirm";
      text: string;
      /** `destination` rỗng: chọn trong `suggestions`. `days` null: chọn trong `day_choices`. `depart_in_months` null: chọn. */
      form: {
        destination: string;
        origin: string | null;
        days: number | null;
        depart_in_months: number | null;
        /** Đi gần (03/12): đi sau mấy ngày, vd "cuối tuần này". */
        depart_in_days?: number | null;
        split_mode: "equal" | "items" | null;
        transport: "bus" | "flight" | "train" | null;
      };
      /** Số ngày tới thứ Bảy gần nhất (giờ sandbox) cho lựa chọn "Cuối tuần này". */
      weekend_in_days?: number;
      /** Nơi xuất phát có lịch chuyến (03/12); `form.origin` null thì thẻ hỏi chọn. */
      origins?: string[];
      /** Câu có nói nơi xuất phát nhưng chưa có lịch chuyến từ đó. */
      origin_unknown?: string | null;
      day_choices: number[];
      suggestions: {
        destination: string;
        estimates: { days: number; per_person: number }[];
      }[];
      /** null: nhập trong thẻ. `budget_hint`: số AI đọc mà Guard không thấy trong câu, chỉ để hiện chữ phụ. */
      budget: number | null;
      budget_hint: number | null;
      budget_scope: "per_person" | "total" | null;
      people_said: number | null;
      ask_people: boolean;
      members: { id: string; name: string }[];
    }
  | {
      type?: undefined;
      fund_id: string;
      vote_id: string;
      card: { total: number; monthly_amount: number; months: number };
    }
  | {
      type?: undefined;
      proposal_id: string;
      intent: "create_fund";
      card: { title: string; amount_per_member: number; total: number };
    };

/** Đúng một trong `budget_per_person` / `budget_total`. `member_ids` rỗng = cả nhóm. */
export type KickoffForm = {
  destination: string;
  origin?: string | null;
  days: number;
  budget_per_person?: number;
  budget_total?: number;
  depart_in_months: number;
  /** Đi gần: đi sau mấy ngày (không kịp kỳ góp tháng nào thì góp 1 lần). */
  depart_in_days?: number | null;
  split_mode?: "equal" | "items";
  member_ids?: string[];
  /** UC10: kế hoạch nháp được thay (giữ chủ quỹ cũ). */
  replaces_fund_id?: string | null;
  /** Đi xe hay bay; bỏ trống = agent gợi ý theo quãng đường (xe ≤ 10 giờ). */
  transport?: "bus" | "flight" | "train";
  /** Thẻ đề xuất: lập kế hoạch đúng các mục đã tick. Hạng 0 = giá ước tính chung. */
  selection?: {
    sight_ids: string[];
    stay_tier: number;
    food_tier: number;
    out_trip_id?: string | null;
    back_trip_id?: string | null;
  };
  /** "Chuyến sau đi đâu?": quỹ đã tất toán, chuyển phần tiền giữ lại sang quỹ mới. */
  carry_from?: string;
};

/** Số liệu thẻ đề xuất đang mở, gửi kèm tin nhắn để agent trả lời câu về budget (02/12). */
export type CardCtx = {
  destination: string;
  people: number;
  budget_total: number;
  total: number;
  scope: "per_person" | "total" | null;
};

export type Group = {
  my_role: "owner" | "member" | "none";
  members: { id: string; name: string; role: "owner" | "member" }[];
  contacts: { id: string; name: string }[];
  suggestions: { id: string; from_name: string; text: string }[];
};

export type Trip = {
  id: string;
  kind: "bus" | "flight" | "train";
  name: string;
  price: number;
  depart_min: number;
  duration_min: number;
};

/** `GET /trips/options`: giá đi lại khứ hồi/người, chỗ ở/người/đêm, ăn/người/ngày, vé/người. */
export type TripOptions =
  | { available: false; destination: string }
  | {
      available: true;
      destination: string;
      origin: string;
      days: number;
      people: number;
      nights: number;
      budget_total: number;
      buffer_pct: number;
      transport: {
        kind: "bus" | "flight" | "train";
        name: string;
        price: number;
        travel_min: number | null;
      }[];
      stay: { tier: number; label: string; price: number }[];
      food: { tier: number; label: string; price: number }[];
      sights: {
        id: string;
        name: string;
        price: number;
        duration_min: number;
        area: string | null;
        media?: SightMedia | null;
      }[];
      capacity_min: number[];
      travel_between_min: number;
      /** Lịch chuyến một chiều (giá giả lập có căn cứ): chiều đi ngày đầu, chiều về ngày cuối. */
      trips: { out: Trip[]; back: Trip[] };
      recommended: {
        transport: "bus" | "flight" | "train" | null;
        stay_tier: number;
        food_tier: number;
        sight_ids: string[];
        out_trip_id: string | null;
        back_trip_id: string | null;
      };
    };

export type VoteOption = { key: string; label: string };

export type PayView = {
  fund_title: string;
  member: string;
  amount_due: number;
  paid: number;
  remaining: number;
};

const post = (path: string, sb: Sandbox, as: string, body: unknown = {}) =>
  call<Record<string, unknown>>(path, {
    method: "POST",
    sandbox: sb,
    as,
    body: JSON.stringify(body),
  });

export const funds = {
  list: (sb: Sandbox, as: string) =>
    call<{ items: FundSummary[] }>("/funds", { sandbox: sb, as }),
  get: (sb: Sandbox, as: string, id: string) =>
    call<Fund>(`/funds/${id}`, { sandbox: sb, as }),
  approveMessage: (sb: Sandbox, as: string, messageId: string) =>
    post(`/messages/${messageId}/approve`, sb, as),
  feed: (sb: Sandbox, as: string, id: string) =>
    call<{ items: FeedItem[]; now_sim: string }>(`/funds/${id}/feed`, {
      sandbox: sb,
      as,
    }),
  plan: (sb: Sandbox, as: string, id: string) =>
    call<TripPlan>(`/trips/${id}/plan`, { sandbox: sb, as }),
  /** Vé của tôi (03/12): vé điện tử riêng của người đang xem, mỗi món đã mua một vé (giả lập). */
  tickets: (sb: Sandbox, as: string, fundId: string) =>
    call<{ tickets: MyTicket[]; simulated: boolean }>(
      `/funds/${fundId}/tickets`,
      {
        sandbox: sb,
        as,
      },
    ),
  /** `yes` / `no`, hoặc key phương án khi vote có `options`. */
  ballot: (sb: Sandbox, as: string, voteId: string, choice: string) =>
    post(`/votes/${voteId}/ballot`, sb, as, { choice }),
  /** Chủ quỹ thêm mức dự phòng tự điền (0–30%) vào phiếu dự phòng đang mở. */
  customOption: (sb: Sandbox, as: string, voteId: string, pct: number) =>
    post(`/votes/${voteId}/custom-option`, sb, as, { pct }),
  /** Xin rút khỏi chuyến: trả `{ proposal_id, refund, lost }`; thẻ xác nhận nằm trong tin riêng. */
  leave: (sb: Sandbox, as: string, fundId: string) =>
    post(`/funds/${fundId}/leave`, sb, as),
  confirm: (sb: Sandbox, as: string, proposalId: string) =>
    post(`/proposals/${proposalId}/confirm`, sb, as),
  cancel: (sb: Sandbox, as: string, proposalId: string) =>
    post(`/proposals/${proposalId}/cancel`, sb, as),
  acceptPact: (sb: Sandbox, as: string, fundId: string) =>
    post(`/funds/${fundId}/pact/accept`, sb, as),
  setPhase: (sb: Sandbox, as: string, fundId: string, to: string) =>
    post(`/trips/${fundId}/phase`, sb, as, { to }),
  /** Ô nhắn sửa kế hoạch: trả cùng khuôn với agent (thẻ xác nhận `plan_edit` hoặc câu hỏi lại). */
  planEdit: (sb: Sandbox, as: string, fundId: string, text: string) =>
    call<{ intent: string; fallback: boolean; reply: AgentReply }>(
      `/trips/${fundId}/plan/edit`,
      {
        method: "POST",
        sandbox: sb,
        as,
        body: JSON.stringify({ text }),
      },
    ),
  /** Nút "Đổi điểm này" trên lịch trình: lấy thẻ đổi điểm. */
  sightOptions: (sb: Sandbox, as: string, fundId: string, fromId: string) =>
    call<AgentReply>(`/trips/${fundId}/plan/sight-options`, {
      method: "POST",
      sandbox: sb,
      as,
      body: JSON.stringify({ from_id: fromId }),
    }),
  /** Đổi điểm: mở phiếu cho cả nhóm. */
  planSight: (
    sb: Sandbox,
    as: string,
    fundId: string,
    fromId: string,
    toId: string,
  ) =>
    call<{ intent: string; fallback: boolean; reply: AgentReply }>(
      `/trips/${fundId}/plan/sight`,
      {
        method: "POST",
        sandbox: sb,
        as,
        body: JSON.stringify({ from_id: fromId, to_id: toId }),
      },
    ),
  /** Đổi vé đi lại: mở phiếu cho cả nhóm (thẻ `transport_change` của agent). */
  planTransport: (
    sb: Sandbox,
    as: string,
    fundId: string,
    outTripId: string,
    backTripId: string,
  ) =>
    call<{ intent: string; fallback: boolean; reply: AgentReply }>(
      `/trips/${fundId}/plan/transport`,
      {
        method: "POST",
        sandbox: sb,
        as,
        body: JSON.stringify({
          out_trip_id: outTripId,
          back_trip_id: backTripId,
        }),
      },
    ),
  /** Góp từ ví; bỏ `amount` = góp hết phần còn thiếu. */
  pay: (sb: Sandbox, as: string, obligationId: string, amount?: number) =>
    post(`/obligations/${obligationId}/pay`, sb, as, {
      idempotency_key: crypto.randomUUID(),
      amount,
    }),
  needTime: (
    sb: Sandbox,
    as: string,
    obligationId: string,
    option: "installment" | "defer" | "bnpl",
    parts?: 2 | 3,
  ) =>
    post(`/obligations/${obligationId}/need-time`, sb, as, { option, parts }),
  /** Trả `{ proposal_id }` (chủ quỹ bấm xác nhận) hoặc `{ vote_id }` (vượt ngưỡng, cả nhóm biểu quyết). */
  purchase: (sb: Sandbox, as: string, planItemId: string) =>
    post(`/plan-items/${planItemId}/purchase`, sb, as),
  /** Chủ quỹ mua nhiều món trong kế hoạch một lần (UC6, không biểu quyết từng món). */
  purchaseBatch: (sb: Sandbox, as: string, fundId: string, itemIds: string[]) =>
    post(`/funds/${fundId}/purchase-batch`, sb, as, { item_ids: itemIds }),
  cashConfirm: (sb: Sandbox, as: string, paymentId: string, ok: boolean) =>
    post(`/payments/${paymentId}/cash-confirm`, sb, as, { ok }),
  recordCash: (
    sb: Sandbox,
    as: string,
    fundId: string,
    userId: string,
    amount: number,
  ) => post(`/funds/${fundId}/cash`, sb, as, { user_id: userId, amount }),
  assign: (sb: Sandbox, as: string, paymentId: string, obligationId: string) =>
    post(`/payments/${paymentId}/assign`, sb, as, {
      obligation_id: obligationId,
    }),
  kickoff: (sb: Sandbox, as: string, form: KickoffForm) =>
    post("/trips", sb, as, form),
  /** Thẻ đề xuất: lựa chọn của điểm đến kèm giá và phần tick sẵn vừa budget. */
  tripOptions: (
    sb: Sandbox,
    as: string,
    q: {
      destination: string;
      origin?: string | null;
      days: number;
      people: number;
      budget_total: number;
    },
  ) =>
    call<TripOptions>(
      `/trips/options?${new URLSearchParams({
        destination: q.destination,
        days: String(q.days),
        people: String(q.people),
        budget_total: String(q.budget_total),
        ...(q.origin ? { origin: q.origin } : {}),
      })}`,
      { sandbox: sb, as },
    ),
  research: (sb: Sandbox, as: string, destination: string) =>
    call<{
      status: "none" | "running" | "done" | "failed";
      error?: string | null;
    }>(
      `/destinations/research?destination=${encodeURIComponent(destination)}`,
      { sandbox: sb, as },
    ),
  agent: (
    sb: Sandbox,
    as: string,
    text: string,
    fundId?: string,
    card?: CardCtx | null,
  ) =>
    call<{ intent: string; fallback: boolean; reply: AgentReply }>(
      "/agent/message",
      {
        method: "POST",
        sandbox: sb,
        as,
        body: JSON.stringify({
          text,
          fund_id: fundId,
          card: card ?? undefined,
        }),
      },
    ),
  bankTransfer: (
    sb: Sandbox,
    body: { fund_id: string; memo: string; amount: number; payer_name: string },
  ) =>
    call<{ payment_id: string; matched: boolean }>("/sim/bank-transfer", {
      method: "POST",
      sandbox: sb,
      body: JSON.stringify(body),
    }),
};

export type ExpenseSummary = {
  id: string;
  merchant: string;
  amount: number;
  payer: "fund" | "member";
  status: string;
  created_by: string;
  receipt_state: ReceiptState | null;
  no_receipt_reason: string | null;
  created_at_sim: string;
};

export type ReceiptState = "reading" | "ai" | "fallback" | "manual";
export type ItemKind = "shared" | "personal";

export type Expense = {
  id: string;
  fund_id: string;
  merchant: string;
  amount: number;
  payer: "fund" | "member";
  status: string;
  created_by: string;
  advanced_by: string | null;
  split: "equal" | "items" | "flat";
  receipt: { id: string; state: ReceiptState | null } | null;
  no_receipt_reason: string | null;
  receipt_total: number | null;
  vat: number;
  service: number;
  discount: number;
  items_total: number;
  duplicate_of: string | null;
  claims_closed: boolean;
  items: {
    id: string;
    name: string;
    qty: number;
    price: number;
    kind: ItemKind;
    claimed_by: string[];
    excluded: string[];
    mine: boolean;
    excluded_me: boolean;
  }[];
  present: { user_id: string; name: string }[];
  absent: { user_id: string; name: string }[];
  me_present: boolean;
  can_edit: boolean;
  can_cancel: boolean;
  result:
    | { shares: { user_id: string; name: string; amount: number }[] }
    | { questions: { text: string }[] };
  /** Khoản ứng trên ngưỡng: cửa sổ 24h phản đối (BL §7.6). */
  contest: {
    until_sim: string;
    open: boolean;
    objections: number;
    eligible: number;
    objected: boolean;
    can_object: boolean;
  } | null;
  /** Xác nhận bill (03/12): mọi người có tên trong bill xác nhận; null = bill không cần xác nhận. */
  confirm: BillConfirmState | null;
};

export type BillConfirmState = {
  until_sim: string | null;
  confirmed: boolean;
  open: boolean;
  required: number;
  answered: number;
  answers: {
    name: string;
    answer: "ok" | "not_mine" | "wrong";
    note: string | null;
  }[];
  waiting: string[];
  my_answer: "ok" | "not_mine" | "wrong" | null;
  can_answer: boolean;
  vote_id: string | null;
};

/** Món sửa tay: cùng khuôn với kết quả đọc bill (`ai::receipt::Receipt`). */
export type BillLines = {
  merchant: string;
  total: number;
  extras: { vat: number; service: number; discount: number };
  items: { name: string; qty: number; price: number; kind_guess: ItemKind }[];
  date: string | null;
};

const authHeaders = (sb: Sandbox, as: string) => ({
  Authorization: `Bearer ${sb.token}`,
  "X-Acting-User": as,
});

export const bills = {
  list: (sb: Sandbox, as: string, fundId: string) =>
    call<{ items: ExpenseSummary[] }>(`/funds/${fundId}/expenses`, {
      sandbox: sb,
      as,
    }),
  get: (sb: Sandbox, as: string, id: string) =>
    call<Expense>(`/expenses/${id}`, { sandbox: sb, as }),
  /** Gửi bill (multipart). Trả `expense_id`, và `vote_id` hoặc `proposal_id` khi quỹ trả. */
  create: async (sb: Sandbox, as: string, fundId: string, form: FormData) => {
    const res = await fetch(`${API_URL}/funds/${fundId}/expenses`, {
      method: "POST",
      headers: authHeaders(sb, as),
      body: form,
    });
    const body = await res.json().catch(() => ({}));
    if (!res.ok) throw new ApiError(res.status, body.error ?? res.statusText);
    return body as {
      expense_id: string;
      vote_id?: string;
      proposal_id?: string;
    };
  },
  /** Đọc bill trước khi gửi để điền sẵn số tiền; `total` null khi chưa đọc được. Không tạo khoản chi. */
  read: async (sb: Sandbox, as: string, fundId: string, image: Blob) => {
    const form = new FormData();
    form.set("image", image, "bill.jpg");
    const res = await fetch(`${API_URL}/funds/${fundId}/receipts/read`, {
      method: "POST",
      headers: authHeaders(sb, as),
      body: form,
    });
    const body = await res.json().catch(() => ({}));
    if (!res.ok) throw new ApiError(res.status, body.error ?? res.statusText);
    return body as {
      total: number | null;
      merchant: string | null;
      summed: boolean;
    };
  },
  /** Ảnh bill qua header xác thực, trả object URL để gắn vào <img>. */
  receiptUrl: async (sb: Sandbox, as: string, id: string) => {
    const res = await fetch(`${API_URL}/expenses/${id}/receipt`, {
      headers: authHeaders(sb, as),
    });
    if (!res.ok) throw new ApiError(res.status, res.statusText);
    return URL.createObjectURL(await res.blob());
  },
  editItems: (sb: Sandbox, as: string, id: string, lines: BillLines) =>
    call<Expense>(`/expenses/${id}/items`, {
      method: "PUT",
      sandbox: sb,
      as,
      body: JSON.stringify(lines),
    }),
  claims: (
    sb: Sandbox,
    as: string,
    id: string,
    body: { item_ids: string[]; excluded_item_ids: string[]; present: boolean },
  ) =>
    call<Expense>(`/expenses/${id}/claims`, {
      method: "POST",
      sandbox: sb,
      as,
      body: JSON.stringify(body),
    }),
  cancel: (sb: Sandbox, as: string, id: string) =>
    post(`/expenses/${id}/cancel`, sb, as),
  object: (sb: Sandbox, as: string, id: string) =>
    call<Expense>(`/expenses/${id}/object`, {
      method: "POST",
      sandbox: sb,
      as,
    }),
  /** Xác nhận bill: đúng / tôi không dùng / bill sai (kèm lý do, mở phiếu cả nhóm). */
  confirm: (
    sb: Sandbox,
    as: string,
    id: string,
    answer: "ok" | "not_mine" | "wrong",
    note?: string,
  ) =>
    call<Expense>(`/expenses/${id}/confirm`, {
      method: "POST",
      sandbox: sb,
      as,
      body: JSON.stringify({ answer, note }),
    }),
};

export type SettleRow = {
  user_id: string;
  name: string;
  paid_in: number;
  advanced: number;
  contributed: number;
  spent: number;
  balance: number;
};

/** GET /funds/:id/settlement: phần của mình; chủ quỹ thấy thêm ai báo sai và việc còn chặn tất toán. */
export type Settlement = {
  status: string;
  until_sim: string | null;
  readiness: "ready" | "waiting" | "disputed";
  mine: SettleRow | null;
  my_confirm: { status: "ok" | "dispute"; note: string | null } | null;
  members: number;
  confirmed: number;
  fund_balance: number;
  contributed: number;
  spent: number;
  is_owner: boolean;
  /** Giữa chuyến (03/12): số dư tạm tính theo bill đã gửi, chưa gửi bảng tất toán. */
  preview?: boolean;
  /** Khoản góp bù đang mở của mình: mã góp (QR chuyển khoản), số còn phải góp. */
  my_top_up?: {
    obligation_id: string;
    pay_code: string;
    remaining: number;
  } | null;
  /** Chủ quỹ: bill đã chi mà chưa chia được (chặn tất toán). */
  open_bill_ids?: string[];
  /** Bill chờ mọi người xác nhận: chưa tính vào số dư, chặn tất toán. */
  pending_bill_ids?: string[];
  /** Chủ quỹ: số dư cả nhóm (thành viên chỉ thấy phần mình). */
  rows?: {
    user_id: string;
    name: string;
    contributed: number;
    spent: number;
    balance: number;
  }[];
  disputes?: { name: string; note: string | null }[];
  cash_held?: number;
  unassigned?: number;
  open_bills?: string[];
  can_settle?: boolean;
  carry: {
    my_choice: "keep" | "defer" | null;
    kept_total: number;
    can_defer: boolean;
    carried_to: string | null;
    reserved: number;
  };
};

export type Report = {
  title: string;
  summary: string;
  highlights: string[];
  ai_written: boolean;
  income: { source: string; amount: number }[];
  income_total: number;
  expenses: {
    id: string;
    merchant: string;
    category: string;
    amount: number;
    payer: "fund" | "member";
    advanced_by: string | null;
    has_receipt: boolean;
    no_receipt_reason: string | null;
  }[];
  spent: number;
  budget: number;
  by_category: { category: string; budget: number | null; actual: number }[];
  fund_balance: number;
  balances: SettleRow[];
};

export type Wrapped = {
  title: string;
  destination: string | null;
  lines: string[];
  ai_written: boolean;
};

export type Settled =
  | {
      result: "done";
      payouts: { user_id: string; name: string; amount: number }[];
      owner_extra: number;
    }
  | {
      result: "waiting";
      owing: { user_id: string; name: string; amount: number }[];
    };

export const settlement = {
  get: (sb: Sandbox, as: string, fundId: string) =>
    call<Settlement>(`/funds/${fundId}/settlement`, { sandbox: sb, as }),
  confirm: (
    sb: Sandbox,
    as: string,
    fundId: string,
    status: "ok" | "dispute",
    note?: string,
  ) => post(`/funds/${fundId}/settlement/confirm`, sb, as, { status, note }),
  resend: (sb: Sandbox, as: string, fundId: string) =>
    post(`/funds/${fundId}/settlement/resend`, sb, as),
  carry: (
    sb: Sandbox,
    as: string,
    fundId: string,
    choice: "keep" | "defer" | null,
  ) => post(`/funds/${fundId}/settlement/carry`, sb, as, { choice }),
  /** Góp thêm phần đang thiếu (cả giữa chuyến): mở khoản góp, rồi trả bằng ví qua `funds.pay`. */
  topUp: (sb: Sandbox, as: string, fundId: string) =>
    post(`/funds/${fundId}/settlement/top-up`, sb, as) as Promise<{
      obligation_id: string;
      amount: number;
      pay_code: string;
    }>,
  /** Bill chưa chia được → chia đều cho người có mặt (cả nhóm nếu không ghi). */
  splitEqual: (sb: Sandbox, as: string, expenseId: string) =>
    post(`/expenses/${expenseId}/split-equal`, sb, as),
  settle: (sb: Sandbox, as: string, fundId: string) =>
    call<Settled>(`/funds/${fundId}/settle`, {
      method: "POST",
      sandbox: sb,
      as,
      body: "{}",
    }),
  report: (sb: Sandbox, as: string, fundId: string) =>
    call<Report>(`/funds/${fundId}/report`, { sandbox: sb, as }),
  wrapped: (sb: Sandbox, as: string, fundId: string) =>
    call<Wrapped>(`/funds/${fundId}/wrapped`, { sandbox: sb, as }),
};

export type Allowance = {
  per_person: number;
  days_left: number;
  remaining: number;
};
export type SwipeInfo = {
  transparent: boolean;
  phase: string | null;
  allowance: Allowance | null;
  me: {
    enabled: boolean;
    code: string | null;
    daily_limit: number | null;
    limit_today: number | null;
    used_today: number;
  };
  members?: {
    user_id: string;
    name: string;
    enabled: boolean;
    daily_limit: number | null;
  }[];
};

export const swipe = {
  get: (sb: Sandbox, as: string, fundId: string) =>
    call<SwipeInfo>(`/funds/${fundId}/swipe`, { sandbox: sb, as }),
  set: (
    sb: Sandbox,
    as: string,
    fundId: string,
    userId: string,
    enabled: boolean,
    dailyLimit: number | null,
  ) =>
    post(`/funds/${fundId}/members/${userId}/swipe`, sb, as, {
      enabled,
      daily_limit: dailyLimit,
    }),
  approve: (sb: Sandbox, as: string, expenseId: string) =>
    post(`/expenses/${expenseId}/swipe-approve`, sb, as),
};

export type SwipeResult =
  | { status: "paid"; expense_id: string }
  | { status: "awaiting_approval"; expense_id: string; until: string }
  | { status: "voting"; expense_id: string; vote_id: string }
  | { status: "existing"; expense_id: string; expense_status: string };
export type ShopView = {
  fund_title: string;
  member: string;
  active: boolean;
  merchants: { id: string; name: string; category: string }[];
  limit_today: number;
  used_today: number;
  left_today: number;
  recent: {
    expense_id: string;
    merchant: string;
    amount: number;
    status: string;
  }[];
  result?: SwipeResult;
};

export const shop = {
  show: (code: string) => call<ShopView>(`/shop/${encodeURIComponent(code)}`),
  submit: (
    code: string,
    merchantId: string,
    amount: number,
    mine: boolean,
    key: string,
    turnstile: string | null,
  ) =>
    call<ShopView>(`/shop/${encodeURIComponent(code)}`, {
      method: "POST",
      body: JSON.stringify({
        merchant_id: merchantId,
        amount,
        mine,
        idempotency_key: key,
        turnstile_token: turnstile,
      }),
    }),
};

export const pay = {
  show: (code: string) => call<PayView>(`/pay/${encodeURIComponent(code)}`),
  submit: (
    code: string,
    amount: number,
    payerName: string,
    key: string,
    turnstile: string | null,
  ) =>
    call<PayView>(`/pay/${encodeURIComponent(code)}`, {
      method: "POST",
      body: JSON.stringify({
        amount,
        payer_name: payerName,
        idempotency_key: key,
        turnstile_token: turnstile,
      }),
    }),
};

export const vnd = (n: number) => `${n.toLocaleString("vi-VN")}đ`;
export const dateVn = (iso: string) =>
  new Date(iso).toLocaleDateString("vi-VN", {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
  });
