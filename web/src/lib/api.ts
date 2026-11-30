export const API_URL = process.env.NEXT_PUBLIC_API_URL ?? "http://localhost:8080";

export type SeededUser = { id: string; name: string; role: "member"; account_number: string };
export type Sandbox = { token: string; session_id: string; users: SeededUser[] };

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
export type InboxItem = { id: string; from: string | null; channel: string; text: string; at: string };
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
  constructor(public status: number, message: string) {
    super(message);
  }
}

async function call<T>(path: string, init: RequestInit & { sandbox?: Sandbox; as?: string } = {}): Promise<T> {
  const headers: Record<string, string> = { "Content-Type": "application/json" };
  if (init.sandbox) headers["Authorization"] = `Bearer ${init.sandbox.token}`;
  if (init.as) headers["X-Acting-User"] = init.as;
  const res = await fetch(`${API_URL}${path}`, { ...init, headers });
  const body = await res.json().catch(() => ({}));
  if (!res.ok) throw new ApiError(res.status, body.error ?? res.statusText);
  return body as T;
}

export const api = {
  createSandbox: () => call<Sandbox>("/sandbox", { method: "POST" }),
  me: (sb: Sandbox, as: string) => call<Me>("/me", { sandbox: sb, as }),
  transfer: (sb: Sandbox, as: string, body: { to_account_number: string; amount: number; memo: string }) =>
    call<{ transaction_id: string; balance: number }>("/transfers", {
      method: "POST",
      sandbox: sb,
      as,
      body: JSON.stringify({ ...body, idempotency_key: crypto.randomUUID() }),
    }),
  advanceClock: (sb: Sandbox, hours: number) =>
    call<{ now_sim: string }>("/sandbox/clock", { method: "POST", sandbox: sb, body: JSON.stringify({ hours }) }),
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
  | { type: "vote"; vote_id: string; subject: string; closes_at_sim: string }
  | { type: "vote_result"; vote_id: string; subject: string; status: string }
  | { type: "proposal"; proposal_id: string; intent: string }
  | { type: "purchase_ready"; plan_item_id: string; name: string; amount: number }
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
  | { type: "unclear_payment"; payment_id: string; amount: number; memo: string; payer_name: string }
  | { type: "fund_open"; fund_id: string };

export type FeedItem = {
  id: string;
  private: boolean;
  text: string;
  card: Card | null;
  status: "sent" | "draft";
  created_at_sim: string;
};

export type Pact = {
  monthly_amount: number;
  collect_day: number;
  months: number;
  lock_sim: string;
  depart_sim: string;
  leave: string[];
  late: string;
  amend: string;
};

export type ObligationStatus = "unpaid" | "partial" | "in_progress" | "paid" | "over";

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
  unpaid?: { obligation_id: string; name: string; status: ObligationStatus; remaining: number }[];
  unclear?: { payment_id: string; amount: number; memo: string; payer_name: string }[];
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
  plan_days: { title: string; activities: string[] }[] | null;
  total: number;
  items: {
    id: string;
    category: string;
    name: string;
    est_amount: number;
    bookable: boolean;
    status: "planned" | "purchased" | "cancelled";
  }[];
  vote: { vote_id: string; status: string; closes_at_sim: string; yes: number; no: number; my_choice: string | null } | null;
  pact: Pact | null;
  pact_accepted: number;
  pact_accepted_by_me: boolean;
};

export type AgentReply =
  | { type: "form"; text: string; forms: string[] }
  | { type: "ask"; text: string; missing: string[] }
  | { type: "text"; text: string }
  | { type?: undefined; fund_id: string; vote_id: string; card: { total: number; monthly_amount: number; months: number } }
  | { type?: undefined; proposal_id: string; intent: "create_fund"; card: { title: string; amount_per_member: number; total: number } };

export type KickoffForm = {
  destination: string;
  days: number;
  budget_per_person: number;
  depart_in_months: number;
  split_mode?: "equal" | "items";
};

export type PayView = { fund_title: string; member: string; amount_due: number; paid: number; remaining: number };

const post = (path: string, sb: Sandbox, as: string, body: unknown = {}) =>
  call<Record<string, unknown>>(path, { method: "POST", sandbox: sb, as, body: JSON.stringify(body) });

export const funds = {
  list: (sb: Sandbox, as: string) => call<{ items: FundSummary[] }>("/funds", { sandbox: sb, as }),
  get: (sb: Sandbox, as: string, id: string) => call<Fund>(`/funds/${id}`, { sandbox: sb, as }),
  feed: (sb: Sandbox, as: string, id: string) =>
    call<{ items: FeedItem[]; now_sim: string }>(`/funds/${id}/feed`, { sandbox: sb, as }),
  plan: (sb: Sandbox, as: string, id: string) => call<TripPlan>(`/trips/${id}/plan`, { sandbox: sb, as }),
  ballot: (sb: Sandbox, as: string, voteId: string, choice: "yes" | "no") =>
    post(`/votes/${voteId}/ballot`, sb, as, { choice }),
  confirm: (sb: Sandbox, as: string, proposalId: string) => post(`/proposals/${proposalId}/confirm`, sb, as),
  cancel: (sb: Sandbox, as: string, proposalId: string) => post(`/proposals/${proposalId}/cancel`, sb, as),
  acceptPact: (sb: Sandbox, as: string, fundId: string) => post(`/funds/${fundId}/pact/accept`, sb, as),
  /** Góp từ ví; bỏ `amount` = góp hết phần còn thiếu. */
  pay: (sb: Sandbox, as: string, obligationId: string, amount?: number) =>
    post(`/obligations/${obligationId}/pay`, sb, as, { idempotency_key: crypto.randomUUID(), amount }),
  needTime: (sb: Sandbox, as: string, obligationId: string, option: "installment" | "defer", parts?: 2 | 3) =>
    post(`/obligations/${obligationId}/need-time`, sb, as, { option, parts }),
  /** Trả `{ proposal_id }` (chủ quỹ bấm xác nhận) hoặc `{ vote_id }` (vượt ngưỡng, cả nhóm biểu quyết). */
  purchase: (sb: Sandbox, as: string, planItemId: string) => post(`/plan-items/${planItemId}/purchase`, sb, as),
  cashConfirm: (sb: Sandbox, as: string, paymentId: string, ok: boolean) =>
    post(`/payments/${paymentId}/cash-confirm`, sb, as, { ok }),
  recordCash: (sb: Sandbox, as: string, fundId: string, userId: string, amount: number) =>
    post(`/funds/${fundId}/cash`, sb, as, { user_id: userId, amount }),
  assign: (sb: Sandbox, as: string, paymentId: string, obligationId: string) =>
    post(`/payments/${paymentId}/assign`, sb, as, { obligation_id: obligationId }),
  kickoff: (sb: Sandbox, as: string, form: KickoffForm) => post("/trips", sb, as, form),
  agent: (sb: Sandbox, as: string, text: string, fundId?: string) =>
    call<{ intent: string; fallback: boolean; reply: AgentReply }>("/agent/message", {
      method: "POST",
      sandbox: sb,
      as,
      body: JSON.stringify({ text, fund_id: fundId }),
    }),
  bankTransfer: (sb: Sandbox, body: { fund_id: string; memo: string; amount: number; payer_name: string }) =>
    call<{ payment_id: string; matched: boolean }>("/sim/bank-transfer", {
      method: "POST",
      sandbox: sb,
      body: JSON.stringify(body),
    }),
};

export const pay = {
  show: (code: string) => call<PayView>(`/pay/${encodeURIComponent(code)}`),
  submit: (code: string, amount: number, payerName: string, key: string) =>
    call<PayView>(`/pay/${encodeURIComponent(code)}`, {
      method: "POST",
      body: JSON.stringify({ amount, payer_name: payerName, idempotency_key: key }),
    }),
};

export const vnd = (n: number) => `${n.toLocaleString("vi-VN")}đ`;
export const dateVn = (iso: string) =>
  new Date(iso).toLocaleDateString("vi-VN", { day: "2-digit", month: "2-digit", year: "numeric" });

