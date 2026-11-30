// Bản đồ hành trình (BL §7.2): xe đi từ nơi xuất phát tới điểm đến, vị trí = số đã tích ÷ dự toán.
// Không nêu tên ai: chỉ có phần trăm.

export function TripMap({
  origin,
  destination,
  collected,
  total,
  waiting = false,
}: {
  origin: string;
  destination: string;
  collected: number;
  total: number;
  waiting?: boolean;
}) {
  const pct = total > 0 ? Math.min(1, Math.max(0, collected / total)) : 0;
  const x0 = 24;
  const x1 = 296;
  const carX = x0 + (x1 - x0) * pct;
  return (
    <figure className="rounded-xl bg-emerald-50 p-3">
      <svg viewBox="0 0 320 90" className="w-full" role="img" aria-label={`Đã tích ${Math.round(pct * 100)}% dự toán`}>
        <path d={`M${x0} 60 C 100 20, 200 95, ${x1} 50`} fill="none" stroke="#a3a3a3" strokeWidth="6" strokeLinecap="round" strokeDasharray="2 10" />
        <circle cx={x0} cy={60} r={7} fill="#525252" />
        <circle cx={x1} cy={50} r={9} fill="#059669" />
        <g transform={`translate(${carX - 14} ${pct < 0.5 ? 38 : 32})`}>
          <rect x="0" y="4" width="28" height="12" rx="4" fill="#2563eb" />
          <rect x="6" y="0" width="14" height="8" rx="2" fill="#60a5fa" />
          <circle cx="7" cy="17" r="3" fill="#171717" />
          <circle cx="21" cy="17" r="3" fill="#171717" />
        </g>
      </svg>
      <figcaption className="flex justify-between text-xs text-neutral-600">
        <span>{origin || "Nơi đi"}</span>
        <span className="font-medium text-emerald-700">
          {Math.round(pct * 100)}%{waiting && " · xe đang chờ ở trạm dừng"}
        </span>
        <span>{destination}</span>
      </figcaption>
    </figure>
  );
}
