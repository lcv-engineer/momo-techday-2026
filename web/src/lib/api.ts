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

export const vnd = (n: number) => `${n.toLocaleString("vi-VN")}đ`;

