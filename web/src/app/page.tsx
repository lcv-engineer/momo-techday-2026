"use client";

import { useCallback, useEffect, useState } from "react";

import { Icon } from "@/components/Icon";
import { MemberPhone } from "@/components/MemberPhone";
import type { Role } from "@/components/Phone";
import { api, ApiError, FeedItem, Fund, funds, FundSummary, Group, Sandbox, TripPlan, vnd } from "@/lib/api";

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

/** Trạng thái từng thành viên trên thanh avatar. */
type MemberStatus = { role: Role | null; voted: "yes" | "no" | null; paid: boolean; waiting: number };

const STEPS: { key: string; label: string; phases: string[] }[] = [
  { key: "plan", label: "Lên kế hoạch", phases: ["kickoff", "planning"] },
  { key: "collect", label: "Tích lũy", phases: ["collecting"] },
  { key: "lock", label: "Chốt quỹ", phases: ["pre_trip"] },
  { key: "travel", label: "Đang đi", phases: ["traveling"] },
  { key: "settle", label: "Tất toán", phases: ["settling", "closed"] },
];

/** Bảng demo (TS §8): 2 điện thoại so sánh (trái: chủ quỹ, phải: thành viên chọn trên thanh avatar). */
export default function Home() {
  const [sandbox, setSandbox] = useState<Sandbox | null>(null);
  const [nowSim, setNowSim] = useState<string | null>(null);
  const [fundList, setFundList] = useState<FundSummary[]>([]);
  const [fundId, setFundId] = useState<string | null>(null);
  const [group, setGroup] = useState<FeedItem[]>([]);
  const [selected, setSelected] = useState<string | null>(null);
  const [statuses, setStatuses] = useState<Record<string, MemberStatus>>({});
  // Nhóm: chủ quỹ là người tạo nhóm; ai chưa được thêm thì "chưa vào nhóm".
  const [team, setTeam] = useState<Group | null>(null);
  const [ownerPlan, setOwnerPlan] = useState<TripPlan | null>(null);
  const [drawer, setDrawer] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    setSandbox(loadSandbox());
  }, []);

  const first = sandbox?.users[0];
  useEffect(() => {
    if (!sandbox || !first) return;
    let live = true;
    const load = () => api.group(sandbox, first.id).then((g) => live && setTeam(g), () => {});
    load();
    const t = setInterval(load, 4000);
    return () => {
      live = false;
      clearInterval(t);
    };
  }, [sandbox, first]);

  const refresh = useCallback(async () => {
    if (!sandbox || !first) return;
    try {
      const [me, list] = await Promise.all([api.me(sandbox, first.id), funds.list(sandbox, first.id)]);
      setNowSim(me.now_sim);
      setFundList(list.items);
      const active = fundId ?? list.items[0]?.id ?? null;
      if (active !== fundId) setFundId(active);
      if (active) {
        const fd = await funds.feed(sandbox, first.id, active);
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
  }, [sandbox, first, fundId]);

  useEffect(() => {
    refresh();
    const t = setInterval(refresh, POLL_MS);
    return () => clearInterval(t);
  }, [refresh]);

  // Thanh avatar: vai trò, đã bầu, đã góp đủ; số việc chờ của chủ quỹ.
  useEffect(() => {
    if (!sandbox || !fundId) {
      setStatuses({});
      setOwnerPlan(null);
      return;
    }
    let stop = false;
    const load = async () => {
      const rows = await Promise.all(
        sandbox.users.map(async (u) => {
          const [f, p] = await Promise.all([
            funds.get(sandbox, u.id, fundId).catch(() => null),
            funds.plan(sandbox, u.id, fundId).catch(() => null),
          ]);
          return { u, f, p };
        }),
      );
      const owner = rows.find((r) => r.f?.my_role === "owner");
      const waiting = owner
        ? (await funds.feed(sandbox, owner.u.id, fundId).catch(() => ({ items: [] as FeedItem[] }))).items.filter((m) => m.open).length
        : 0;
      if (stop) return;
      setStatuses(
        Object.fromEntries(
          rows.map(({ u, f, p }) => [
            u.id,
            {
              role: f?.my_role ?? null,
              voted: p?.vote?.status === "open" ? (p.vote.my_choice as "yes" | "no" | null) : null,
              paid: f?.mine?.status === "paid",
              waiting: f?.my_role === "owner" ? waiting : 0,
            },
          ]),
        ),
      );
      setOwnerPlan(owner?.p ?? null);
    };
    load();
    const t = setInterval(load, 4000);
    return () => {
      stop = true;
      clearInterval(t);
    };
  }, [sandbox, fundId]);

  const start = async () => {
    setBusy(true);
    setError(null);
    try {
      // Demo: nhóm mới chỉ có chủ quỹ (An); chủ quỹ thêm từng người vào nhóm (quyết định 02/12).
      const sb = await api.createSandbox(true);
      saveSandbox(sb);
      setSandbox(sb);
      setFundId(null);
      setSelected(null);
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

  const reset = () => {
    saveSandbox(null);
    setSandbox(null);
    setFundId(null);
    setFundList([]);
    setGroup([]);
    setSelected(null);
    setDrawer(false);
  };

  if (!sandbox || !first) {
    return (
      <main className="grid min-h-screen place-items-center px-4">
        <div className="max-w-md rounded-3xl bg-white p-8 text-center shadow-xl">
          <span className="mx-auto grid h-14 w-14 place-items-center rounded-2xl bg-brand-600 text-white">
            <Icon name="wallet" className="h-7 w-7" />
          </span>
          <h1 className="mt-4 text-2xl font-semibold">Thủ quỹ AI</h1>
          <p className="mt-2 text-sm text-neutral-500">
            Thủ quỹ cho nhóm bạn: lên kế hoạch chuyến đi bằng một câu, góp quỹ, mua dịch vụ, chia bill, tất toán. Ví mô
            phỏng, dữ liệu tổng hợp; mỗi phiên demo là một sandbox riêng.
          </p>
          <button className="btn-primary mt-6 w-full py-3 text-base" disabled={busy} onClick={start}>
            Bắt đầu demo
          </button>
          {error && <p className="mt-4 text-sm text-rose-700">{error}</p>}
        </div>
      </main>
    );
  }

  const groupOwner = team?.members.find((m) => m.role === "owner")?.id;
  const inGroup = (id: string) => !team || team.members.some((m) => m.id === id);
  const ownerId = groupOwner ?? Object.entries(statuses).find(([, s]) => s.role === "owner")?.[0] ?? first.id;
  const others = sandbox.users.filter((u) => u.id !== ownerId);
  const rightId = selected && selected !== ownerId ? selected : others[0]?.id;
  const ownerUser = sandbox.users.find((u) => u.id === ownerId) ?? first;
  const rightUser = sandbox.users.find((u) => u.id === rightId);
  const hasOwner = !!groupOwner || Object.values(statuses).some((s) => s.role === "owner");
  const stepIndex = ownerPlan ? STEPS.findIndex((s) => s.phases.includes(ownerPlan.phase)) : -1;

  return (
    <main className="flex h-dvh flex-col overflow-hidden">
      <header className="z-30 shrink-0 border-b border-neutral-200 bg-white/85 backdrop-blur">
        <div className="mx-auto flex max-w-[1600px] items-center justify-between gap-6 px-4 py-1.5">
          <div className="flex shrink-0 items-center gap-3">
            <span className="grid h-9 w-9 place-items-center rounded-xl bg-brand-600 text-white">
              <Icon name="wallet" className="h-5 w-5" />
            </span>
            <div>
              <p className="font-semibold leading-tight">Thủ quỹ AI</p>
              <p className="text-xs text-neutral-500">Ví mô phỏng · dữ liệu tổng hợp</p>
            </div>
          </div>
          {/* Tiến trình chuyến đi: 5 giai đoạn của sơ đồ use case. */}
          <ol className="flex min-w-0 flex-1 items-center gap-1 overflow-x-auto">
            {STEPS.map((s, i) => {
              const done = i < stepIndex;
              const now = i === stepIndex || (stepIndex < 0 && i === 0);
              return (
                <li key={s.key} className="flex min-w-fit flex-1 items-center gap-2">
                  <span
                    className={`grid h-7 w-7 shrink-0 place-items-center rounded-full text-xs font-semibold ${
                      now ? "bg-brand-600 text-white ring-4 ring-brand-100" : done ? "bg-emerald-500 text-white" : "bg-neutral-200 text-neutral-500"
                    }`}
                  >
                    {done ? <Icon name="check" className="h-4 w-4" /> : i + 1}
                  </span>
                  <span className={`text-sm ${now ? "font-semibold text-brand-700" : done ? "text-neutral-700" : "text-neutral-400"}`}>{s.label}</span>
                  {i < STEPS.length - 1 && <span className={`mx-1 h-0.5 min-w-4 flex-1 rounded ${done ? "bg-emerald-400" : "bg-neutral-200"}`} />}
                </li>
              );
            })}
          </ol>
          <div className="flex shrink-0 items-center gap-3">
            <span className="hidden rounded-full bg-neutral-100 px-3 py-1 text-xs text-neutral-600 sm:inline">
              Giờ sandbox: {nowSim ? new Date(nowSim).toLocaleString("vi-VN") : "…"}
            </span>
            <button className="btn-ghost flex items-center gap-2" onClick={() => setDrawer(true)}>
              <Icon name="sliders" className="h-4 w-4" />
              Bảng điều khiển demo
            </button>
          </div>
        </div>
      </header>

      <div className="mx-auto flex min-h-0 w-full max-w-[1600px] flex-1 flex-col gap-2 px-4 py-2 lg:flex-row lg:gap-6">
        {error && <p className="rounded-lg bg-rose-50 p-2 text-sm text-rose-700">{error}</p>}

        {/* Thanh thành viên (bấm để đổi điện thoại bên phải): màn lớn là cột bên trái (03/12), màn nhỏ là một hàng. */}
        <div className="flex shrink-0 flex-wrap items-stretch gap-2 lg:w-60 lg:flex-col lg:flex-nowrap lg:self-start">
        <section className="flex max-w-full shrink-0 items-center gap-3 overflow-x-auto rounded-2xl bg-white px-3 py-1.5 shadow-sm ring-1 ring-neutral-100 lg:flex-col lg:items-stretch lg:gap-1.5 lg:overflow-visible lg:p-3">
          <span className="shrink-0 text-xs font-medium text-neutral-500 lg:px-1 lg:pb-1">Nhóm ({sandbox.users.length})</span>
          {sandbox.users.map((u) => {
            const st = statuses[u.id];
            const isOwner = u.id === ownerId && hasOwner;
            const active = u.id === rightId || u.id === ownerId;
            return (
              <button
                key={u.id}
                onClick={() => u.id !== ownerId && setSelected(u.id)}
                className={`flex shrink-0 items-center gap-2 rounded-full py-1 pl-1 pr-3 text-left transition lg:rounded-xl lg:py-1.5 lg:pl-1.5 ${
                  u.id === rightId ? "bg-brand-50 ring-2 ring-brand-500" : isOwner ? "bg-amber-50 ring-1 ring-amber-300" : "hover:bg-neutral-50"
                }`}
                title={isOwner ? "Chủ quỹ: luôn hiện ở màn trái" : "Bấm để xem góc nhìn của người này ở màn phải"}
              >
                <span
                  className={`relative grid h-8 w-8 place-items-center rounded-full text-sm font-semibold ${
                    isOwner ? "bg-amber-400 text-neutral-900" : active ? "bg-brand-600 text-white" : "bg-neutral-200 text-neutral-700"
                  }`}
                >
                  {u.name.charAt(0)}
                  {isOwner && (
                    <span className="absolute -right-1 -top-1 grid h-4 w-4 place-items-center rounded-full bg-white text-amber-600 shadow">
                      <Icon name="crown" className="h-3 w-3" />
                    </span>
                  )}
                </span>
                <span className="leading-tight">
                  <span className="block text-sm font-medium">{u.name}</span>
                  <span className="flex flex-wrap items-center gap-x-2 text-[11px] text-neutral-500">
                    <span>{isOwner ? "Chủ quỹ" : !inGroup(u.id) ? "Chưa vào nhóm" : st?.role ? "Thành viên" : fundId ? "Chưa vào chuyến" : "Thành viên nhóm"}</span>
                    {st?.voted === "yes" && (
                      <span className="flex items-center gap-0.5 text-emerald-700" title="Đã đồng ý kế hoạch">
                        <Icon name="circle-check" className="h-3.5 w-3.5" />
                        Đồng ý
                      </span>
                    )}
                    {st?.voted === "no" && (
                      <span className="flex items-center gap-0.5 text-rose-700" title="Không đồng ý kế hoạch">
                        <Icon name="circle-x" className="h-3.5 w-3.5" />
                        Không
                      </span>
                    )}
                    {st?.paid && (
                      <span className="flex items-center gap-0.5 text-emerald-700" title="Đã góp đủ kỳ này">
                        <Icon name="wallet" className="h-3.5 w-3.5" />
                        Đã góp
                      </span>
                    )}
                    {!!st?.waiting && (
                      <span className="flex items-center gap-0.5 text-amber-700" title="Việc chờ chủ quỹ xử lý">
                        <Icon name="bell" className="h-3.5 w-3.5" />
                        {st.waiting}
                      </span>
                    )}
                  </span>
                </span>
              </button>
            );
          })}
        </section>
        </div>

        {/* Hai điện thoại: trái chủ quỹ (hoặc người lên kèo khi chưa có quỹ), phải thành viên đang chọn. */}
        <section className="mx-auto grid min-h-0 w-full max-w-6xl flex-1 justify-items-center gap-8 md:grid-cols-2">
          <div className="flex h-full min-h-0 w-full max-w-[390px] flex-col">
            <p className="mb-1 text-center text-xs font-medium uppercase tracking-wide text-neutral-500">
              {hasOwner ? "Góc nhìn chủ quỹ" : "Người lên kèo"}
            </p>
            <MemberPhone key={ownerUser.id} sandbox={sandbox} user={ownerUser} fundId={fundId} onFundCreated={setFundId} />
          </div>
          {rightUser && (
            <div className="flex h-full min-h-0 w-full max-w-[390px] flex-col">
              <p className="mb-1 text-center text-xs font-medium uppercase tracking-wide text-neutral-500">
                Góc nhìn thành viên · bấm avatar để đổi người
              </p>
              <MemberPhone key={rightUser.id} sandbox={sandbox} user={rightUser} fundId={fundId} onFundCreated={setFundId} />
            </div>
          )}
        </section>
      </div>

      {/* Ngăn kéo công cụ demo: không phải tính năng của app. */}
      {drawer && <div className="fixed inset-0 z-40 bg-black/30" onClick={() => setDrawer(false)} aria-hidden />}
      <aside
        className={`fixed inset-y-0 right-0 z-50 w-full max-w-sm space-y-4 overflow-y-auto bg-neutral-50 p-4 shadow-2xl transition-transform ${
          drawer ? "translate-x-0" : "translate-x-full"
        }`}
        aria-label="Bảng điều khiển demo"
      >
        <div className="flex items-center justify-between">
          <div>
            <p className="font-semibold">Bảng điều khiển demo</p>
            <p className="text-xs text-neutral-500">Công cụ cho người trình bày, không phải tính năng của app.</p>
          </div>
          <button className="rounded-full p-2 hover:bg-neutral-200" onClick={() => setDrawer(false)} aria-label="Đóng">
            <Icon name="close" />
          </button>
        </div>
        <div className="rounded-2xl bg-white p-3 text-sm shadow-sm">
          <p className="font-medium">Thời gian</p>
          <p className="text-xs text-neutral-500">Giờ sandbox: {nowSim ? new Date(nowSim).toLocaleString("vi-VN") : "…"}</p>
          <div className="mt-2 grid grid-cols-3 gap-2">
            <button className="btn-ghost px-2" onClick={() => advance(24)}>
              +1 ngày
            </button>
            <button className="btn-ghost px-2" onClick={() => advance(24 * 7)}>
              +1 tuần
            </button>
            <button className="btn-ghost px-2" onClick={() => advance(24 * 30)}>
              +1 tháng
            </button>
          </div>
        </div>
        {fundList.length > 1 && (
          <div className="rounded-2xl bg-white p-3 text-sm shadow-sm">
            <p className="font-medium">Quỹ đang xem</p>
            <select className="input" value={fundId ?? ""} onChange={(e) => setFundId(e.target.value)} aria-label="Chọn quỹ">
              {fundList.map((f) => (
                <option key={f.id} value={f.id}>
                  {f.title}
                  {f.status === "cancelled" ? " (đã thay)" : ""}
                </option>
              ))}
            </select>
          </div>
        )}
        <GroupChat items={group} />
        {fundId && <BankPanel sandbox={sandbox} fundId={fundId} ownerId={ownerId} />}
        {ownerPlan && <IncidentPanel sandbox={sandbox} plan={ownerPlan} ownerId={ownerId} />}
        <button className="btn-ghost w-full" onClick={reset}>
          Phiên mới
        </button>
      </aside>
    </main>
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

/** Giả lập sự cố với món đã mua (03/12): hủy chuyến, trễ > 3 giờ, đóng cửa. Agent tự khiếu nại, tiền hoàn về quỹ
 * sau vài giờ (tua đồng hồ để thấy kết quả). */
function IncidentPanel({ sandbox, plan, ownerId }: { sandbox: Sandbox; plan: TripPlan; ownerId: string }) {
  const bought = plan.items.filter((i) => i.status === "purchased" && i.bookable);
  const [item, setItem] = useState("");
  const [kind, setKind] = useState<"cancelled" | "delayed" | "closed">("cancelled");
  const [msg, setMsg] = useState<string | null>(null);
  if (bought.length === 0) return null;
  const pick = item || bought[0].id;
  const send = async () => {
    try {
      const r = await api.incident(sandbox, ownerId, pick, kind);
      setMsg(`Agent đã gửi khiếu nại ${r.code}. Tua +${r.resolves_in_hours} giờ để thấy tiền hoàn về quỹ.`);
    } catch (e) {
      setMsg(e instanceof Error ? e.message : "Lỗi");
    }
  };
  return (
    <div className="rounded-2xl bg-white p-3 text-sm shadow-sm">
      <p className="font-medium">Giả lập sự cố</p>
      <p className="text-xs text-neutral-500">Chọn món đã mua và sự cố; agent tự khiếu nại nhà cung cấp.</p>
      <select className="input mt-2" value={pick} onChange={(e) => setItem(e.target.value)} aria-label="Món gặp sự cố">
        {bought.map((i) => (
          <option key={i.id} value={i.id}>
            {i.name}
          </option>
        ))}
      </select>
      <div className="mt-2 grid grid-cols-3 gap-1">
        {(
          [
            ["cancelled", "Hủy chuyến"],
            ["delayed", "Trễ > 3 giờ"],
            ["closed", "Đóng cửa"],
          ] as const
        ).map(([k, l]) => (
          <button key={k} className={k === kind ? "btn-primary px-1 text-xs" : "btn-ghost px-1 text-xs"} onClick={() => setKind(k)}>
            {l}
          </button>
        ))}
      </div>
      <button className="btn-primary mt-2 w-full" onClick={send}>
        Gây sự cố
      </button>
      <div className="mt-2 grid grid-cols-2 gap-1">
        <button className="btn-ghost px-2 text-xs" onClick={() => api.advanceClock(sandbox, 2)}>
          Tua +2 giờ
        </button>
      </div>
      {msg && <p className="mt-2 text-xs text-neutral-700">{msg}</p>}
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
