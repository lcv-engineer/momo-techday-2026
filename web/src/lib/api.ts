export const API_URL = process.env.NEXT_PUBLIC_API_URL ?? "http://localhost:8080";

export type SeededUser = { id: string; name: string; role: "sender" | "receiver"; account_number: string };
export type Sandbox = { token: string; session_id: string; users: SeededUser[] };

export type Tx = {
  id: string;
  from: string;
  to: string;
  amount: number;
  memo: string;
  kind: "transfer" | "refund";
  at: string;
  outgoing: boolean;
};
export type InboxItem = { id: string; from: string | null; channel: string; text: string; case_id: string | null; at: string };
export type Me = {
  user_id: string;
  name: string;
  account_number: string;
  balance: number;
  now_sim: string;
  contacts: { alias: string; number: string }[];
  transactions: Tx[];
  inbox: InboxItem[];
};
export type Precheck = {
  precheck_id: string;
  recipient_name: string;
  risk: number;
  alert: boolean;
  signals: string[];
  message: string | null;
  suggested_amount: number | null;
  fallback_used: boolean;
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
  precheck: (sb: Sandbox, as: string, to_account_number: string, amount: number, memo: string) =>
    call<Precheck>("/transfers/precheck", {
      method: "POST",
      sandbox: sb,
      as,
      body: JSON.stringify({ to_account_number, amount, memo }),
    }),
  transfer: (sb: Sandbox, as: string, body: { to_account_number: string; amount: number; memo: string; precheck_id?: string }) =>
    call<{ transaction_id: string; balance: number }>("/transfers", {
      method: "POST",
      sandbox: sb,
      as,
      body: JSON.stringify({ ...body, idempotency_key: crypto.randomUUID() }),
    }),
  reportMistake: (sb: Sandbox, as: string, original_tx_id: string) =>
    call<{ case_id: string; state: string; verify_code: string }>("/refund-cases", {
      method: "POST",
      sandbox: sb,
      as,
      body: JSON.stringify({ original_tx_id, reason: "Chuyển nhầm" }),
    }),
  // Không gửi body: tiền luôn về đúng tài khoản gốc, đúng số tiền gốc.
  acceptRefund: (sb: Sandbox, as: string, caseId: string) =>
    call<{ state: string }>(`/refund-cases/${caseId}/accept`, { method: "POST", sandbox: sb, as }),
  declineRefund: (sb: Sandbox, as: string, caseId: string, reason: string) =>
    call<{ state: string }>(`/refund-cases/${caseId}/decline`, {
      method: "POST",
      sandbox: sb,
      as,
      body: JSON.stringify({ reason }),
    }),
  advanceClock: (sb: Sandbox, hours: number) =>
    call<{ now_sim: string }>("/sandbox/clock", { method: "POST", sandbox: sb, body: JSON.stringify({ hours }) }),
};

export const vnd = (n: number) => `${n.toLocaleString("vi-VN")}đ`;

/** Đọc to cho chế độ người lớn tuổi. Máy không có giọng tiếng Việt thì bỏ qua. */
export function speak(text: string) {
  if (typeof window === "undefined" || !("speechSynthesis" in window)) return;
  const voice = window.speechSynthesis.getVoices().find((v) => v.lang.toLowerCase().startsWith("vi"));
  if (!voice) return;
  const u = new SpeechSynthesisUtterance(text);
  u.voice = voice;
  u.lang = voice.lang;
  window.speechSynthesis.cancel();
  window.speechSynthesis.speak(u);
}
