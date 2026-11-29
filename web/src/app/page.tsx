"use client";

import { useCallback, useEffect, useState } from "react";

import { MemberPhone } from "@/components/MemberPhone";
import { api, ApiError, FeedItem, Fund, funds, FundSummary, Sandbox, vnd } from "@/lib/api";

const STORAGE_KEY = "thuquy.sandbox";
const POLL_MS = 1500;

function loadSandbox(): Sandbox | null {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    return raw ? (JSON.parse(raw) as Sandbox) : null;
  } catch {
    return null;
  }
}

function saveSandbox(sb: Sandbox | null) {
  try {
    if (sb) window.localStorage.setItem(STORAGE_KEY, JSON.stringify(sb));
    else window.localStorage.removeItem(STORAGE_KEY);
  } catch {
    /* trình duyệt chặn storage: bỏ qua, phiên chỉ mất khi tải lại trang */
  }
}

/** Bảng demo (TS §8): điện thoại thành viên (chọn 3 trong 5), khung chat nhóm, bảng điều khiển. */
export default function Home() {
  const [sandbox, setSandbox] = useState<Sandbox | null>(null);
  const [nowSim, setNowSim] = useState<string | null>(null);
  const [fundList, setFundList] = useState<FundSummary[]>([]);
  const [fundId, setFundId] = useState<string | null>(null);
  const [group, setGroup] = useState<FeedItem[]>([]);
  const [shown, setShown] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    const sb = loadSandbox();
    setSandbox(sb);
    if (sb) setShown(sb.users.slice(0, 3).map((u) => u.id));
  }, []);

  const owner = sandbox?.users[0];

  const refresh = useCallback(async () => {
    if (!sandbox || !owner) return;
    try {
      const [me, list] = await Promise.all([api.me(sandbox, owner.id), funds.list(sandbox, owner.id)]);
      setNowSim(me.now_sim);
      setFundList(list.items);
      const active = fundId ?? list.items[0]?.id ?? null;
      if (active !== fundId) setFundId(active);
      if (active) {
        const fd = await funds.feed(sandbox, owner.id, active);
        setGroup(fd.items.filter((m) => !m.private && m.status === "sent"));
      }
      setError(null);
    } catch (e) {
      if (e instanceof ApiError && e.status === 401) {
        saveSandbox(null);
        setSandbox(null);
      } else {
        setError("Không kết nối được máy chủ.");
      }
    }
  }, [sandbox, owner, fundId]);

  useEffect(() => {
    refresh();
    const t = setInterval(refresh, POLL_MS);
    return () => clearInterval(t);
  }, [refresh]);

  const start = async () => {
    setBusy(true);
    setError(null);
    try {
      const sb = await api.createSandbox();
      saveSandbox(sb);
      setSandbox(sb);
      setShown(sb.users.slice(0, 3).map((u) => u.id));
      setFundId(null);
    } catch {
      setError("Không tạo được phiên demo.");
    } finally {
      setBusy(false);
    }
  };

  const advance = async (hours: number) => {
    if (!sandbox) return;
    await api.advanceClock(sandbox, hours);
    refresh();
  };

  if (!sandbox) {
    return (
      <main className="mx-auto max-w-6xl px-4 py-8">
        <Header />
        <button className="btn-primary" disabled={busy} onClick={start}>
          Bắt đầu demo
        </button>
        {error && <p className="mt-4 text-sm text-rose-700">{error}</p>}
      </main>
    );
  }

  return (
    <main className="mx-auto max-w-[1400px] px-4 py-6">
      <Header />
      <section className="mb-4 flex flex-wrap items-center gap-2 text-sm">
        <span className="text-neutral-500">Giờ sandbox: {nowSim ? new Date(nowSim).toLocaleString("vi-VN") : "…"}</span>
        <button className="btn-ghost" onClick={() => advance(24)}>
          Tua +1 ngày
        </button>
        <button className="btn-ghost" onClick={() => advance(24 * 7)}>
          Tua +1 tuần
        </button>
        <button className="btn-ghost" onClick={() => advance(24 * 30)}>
          Tua +1 tháng
        </button>
        <button
          className="btn-ghost"
          onClick={() => {
            saveSandbox(null);
            setSandbox(null);
            setFundId(null);
            setFundList([]);
            setGroup([]);
          }}
        >
          Phiên mới
        </button>
        {fundList.length > 1 && (
          <select className="input mt-0 w-auto" value={fundId ?? ""} onChange={(e) => setFundId(e.target.value)} aria-label="Chọn quỹ">
            {fundList.map((f) => (
              <option key={f.id} value={f.id}>
                {f.title}
              </option>
            ))}
          </select>
        )}
      </section>
      {error && <p className="mb-4 rounded-lg bg-rose-50 p-2 text-sm text-rose-700">{error}</p>}

      <section className="mb-4 flex flex-wrap gap-2 text-sm">
        <span className="text-neutral-500">Hiện điện thoại:</span>
        {sandbox.users.map((u) => (
          <label key={u.id} className="flex items-center gap-1">
            <input
              type="checkbox"
              checked={shown.includes(u.id)}
              onChange={(e) => setShown((s) => (e.target.checked ? [...s, u.id] : s.filter((x) => x !== u.id)))}
            />
            {u.name}
          </label>
        ))}
      </section>

      <div className="grid gap-6 lg:grid-cols-[1fr_320px]">
        <div className="flex flex-wrap justify-center gap-6">
          {sandbox.users
            .filter((u) => shown.includes(u.id))
            .map((u) => (
              <MemberPhone key={u.id} sandbox={sandbox} user={u} fundId={fundId} onFundCreated={setFundId} />
            ))}
        </div>
        <aside className="space-y-4">
          <GroupChat items={group} />
          {fundId && owner && <BankPanel sandbox={sandbox} fundId={fundId} ownerId={owner.id} />}
        </aside>
      </div>
    </main>
  );
}

function Header() {
  return (
    <header className="mb-4">
      <h1 className="text-2xl font-semibold">Thủ quỹ AI</h1>
      <p className="text-sm text-neutral-500">Ví mô phỏng, dữ liệu tổng hợp. Mỗi phiên demo là một sandbox riêng.</p>
    </header>
  );
}

function GroupChat({ items }: { items: FeedItem[] }) {
  return (
    <div className="rounded-2xl bg-white p-3 text-sm text-neutral-900 shadow">
      <p className="mb-2 font-medium">Khung chat nhóm</p>
      <div className="max-h-[360px] space-y-2 overflow-y-auto">
        {items.length === 0 && <p className="text-neutral-500">Chưa có tin nào.</p>}
        {items.map((m) => (
          <p key={m.id} className="rounded-lg bg-neutral-100 p-2">
            {m.text}
          </p>
        ))}
      </div>
    </div>
  );
}

/** Giả lập chuyển khoản ngân hàng vào quỹ (TS §8): đúng mã, sai mã, thiếu, trùng. */
function BankPanel({ sandbox, fundId, ownerId }: { sandbox: Sandbox; fundId: string; ownerId: string }) {
  const [who, setWho] = useState(sandbox.users[1]?.id ?? "");
  const [msg, setMsg] = useState<string | null>(null);

  const send = async (mode: "code" | "nocode" | "short" | "dup") => {
    try {
      // Mã góp chỉ chính người đó thấy: bảng điều khiển đọc bằng vai người đó.
      const f: Fund = await funds.get(sandbox, who, fundId);
      if (!f.mine) {
        setMsg("Người này không có phần góp trong quỹ.");
        return;
      }
      const name = sandbox.users.find((u) => u.id === who)?.name ?? "";
      const due = f.mine.amount_due;
      const remaining = due - f.mine.paid;
      // Trùng: chuyển lại đủ một lần nữa (thành tín dụng). Thiếu: một nửa phần phải góp.
      const amount = mode === "short" ? Math.round(due / 2 / 1000) * 1000 : mode === "dup" || remaining <= 0 ? due : remaining;
      const memo = mode === "nocode" ? `${name} gop quy` : `${f.mine.pay_code} ${name}`;
      const r = await funds.bankTransfer(sandbox, { fund_id: fundId, memo, amount, payer_name: name.toUpperCase() });
      setMsg(`${vnd(amount)} từ ${name}: ${r.matched ? "khớp theo mã" : "vào hộp chưa rõ của chủ quỹ"}`);
    } catch (e) {
      setMsg(e instanceof Error ? e.message : "Lỗi");
    }
  };

  return (
    <div className="rounded-2xl bg-white p-3 text-sm text-neutral-900 shadow">
      <p className="mb-2 font-medium">Giả lập chuyển khoản ngân hàng</p>
      <select className="input" value={who} onChange={(e) => setWho(e.target.value)} aria-label="Người chuyển">
        {sandbox.users
          .filter((u) => u.id !== ownerId)
          .map((u) => (
            <option key={u.id} value={u.id}>
              {u.name}
            </option>
          ))}
      </select>
      <div className="mt-2 grid grid-cols-2 gap-2">
        <button className="btn-ghost" onClick={() => send("code")}>
          Đúng mã
        </button>
        <button className="btn-ghost" onClick={() => send("nocode")}>
          Không có mã
        </button>
        <button className="btn-ghost" onClick={() => send("short")}>
          Chuyển thiếu
        </button>
        <button className="btn-ghost" onClick={() => send("dup")}>
          Chuyển trùng
        </button>
      </div>
      {msg && <p className="mt-2 text-xs text-neutral-600">{msg}</p>}
    </div>
  );
}
