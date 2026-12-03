import type { ReactNode } from "react";

/**
 * Bộ icon nét mảnh 24×24 (stroke 2, đầu tròn), vẽ tay để không thêm thư viện. Dùng thay cho ký tự ★ ✓ ✕ ₫.
 * Thêm icon: một mục trong `shapes`, chỉ dùng hình cơ bản để nét đều nhau.
 */
const shapes: Record<string, ReactNode> = {
  check: <polyline points="20 6 9 17 4 12" />,
  close: (
    <>
      <line x1="18" y1="6" x2="6" y2="18" />
      <line x1="6" y1="6" x2="18" y2="18" />
    </>
  ),
  "circle-check": (
    <>
      <circle cx="12" cy="12" r="9.5" />
      <polyline points="8.5 12.5 11 15 15.5 9.5" />
    </>
  ),
  "circle-x": (
    <>
      <circle cx="12" cy="12" r="9.5" />
      <line x1="15" y1="9" x2="9" y2="15" />
      <line x1="9" y1="9" x2="15" y2="15" />
    </>
  ),
  ban: (
    <>
      <circle cx="12" cy="12" r="9.5" />
      <line x1="5.3" y1="5.3" x2="18.7" y2="18.7" />
    </>
  ),
  clock: (
    <>
      <circle cx="12" cy="12" r="9.5" />
      <polyline points="12 7 12 12 15.5 14" />
    </>
  ),
  info: (
    <>
      <circle cx="12" cy="12" r="9.5" />
      <line x1="12" y1="11" x2="12" y2="16.5" />
      <line x1="12" y1="7.5" x2="12" y2="7.6" />
    </>
  ),
  scale: (
    <>
      <line x1="12" y1="3.5" x2="12" y2="20" />
      <line x1="7.5" y1="20" x2="16.5" y2="20" />
      <line x1="4.5" y1="7" x2="19.5" y2="7" />
      <path d="M4.5 7 2 13a2.5 2.5 0 0 0 5 0L4.5 7z" />
      <path d="M19.5 7 17 13a2.5 2.5 0 0 0 5 0l-2.5-6z" />
    </>
  ),
  crown: (
    <>
      <path d="M3.5 8 7.5 12 12 5.5 16.5 12 20.5 8 19 17H5L3.5 8z" />
      <line x1="5" y1="20" x2="19" y2="20" />
    </>
  ),
  wallet: (
    <>
      <rect x="3" y="6" width="18" height="14" rx="2.5" />
      <path d="M3 9.5h15" />
      <path d="M6.5 6V5a2 2 0 0 1 2-2h8" />
      <circle cx="16.5" cy="14" r="1.2" />
    </>
  ),
  chat: (
    <path d="M20.5 12a8.5 8.5 0 0 1-12.4 7.5L3.5 20.5l1.1-4.3A8.5 8.5 0 1 1 20.5 12z" />
  ),
  map: (
    <>
      <polygon points="3 6.5 9 4 15 6.5 21 4 21 17.5 15 20 9 17.5 3 20 3 6.5" />
      <line x1="9" y1="4" x2="9" y2="17.5" />
      <line x1="15" y1="6.5" x2="15" y2="20" />
    </>
  ),
  shield: (
    <>
      <path d="M12 21s7.5-3.5 7.5-9.5V5.5L12 3 4.5 5.5v6C4.5 17.5 12 21 12 21z" />
      <polyline points="9 12 11.2 14.2 15.2 10" />
    </>
  ),
  plane: (
    <>
      <path d="M21 15.5v-2l-8-5V4a1.5 1.5 0 0 0-3 0v4.5l-8 5v2l8-2.5V18l-2.5 1.8V21l4-1.2 4 1.2v-1.2L13 18v-5z" />
    </>
  ),
  bus: (
    <>
      <rect x="4" y="3" width="16" height="15" rx="2.5" />
      <line x1="4" y1="11" x2="20" y2="11" />
      <line x1="4" y1="6.5" x2="20" y2="6.5" />
      <line x1="7" y1="18" x2="7" y2="21" />
      <line x1="17" y1="18" x2="17" y2="21" />
      <circle cx="8" cy="14.5" r="0.6" />
      <circle cx="16" cy="14.5" r="0.6" />
    </>
  ),
  train: (
    <>
      <rect x="5" y="3" width="14" height="14" rx="3" />
      <line x1="5" y1="10" x2="19" y2="10" />
      <circle cx="9" cy="13.5" r="0.6" />
      <circle cx="15" cy="13.5" r="0.6" />
      <line x1="8" y1="21" x2="10" y2="17" />
      <line x1="16" y1="21" x2="14" y2="17" />
    </>
  ),
  vote: (
    <>
      <rect x="4" y="4" width="16" height="16" rx="3" />
      <polyline points="8.5 12 11 14.5 15.5 9.5" />
    </>
  ),
  receipt: (
    <>
      <path d="M5 3h14v18l-2.3-1.5L14.3 21 12 19.5 9.7 21l-2.4-1.5L5 21V3z" />
      <line x1="8.5" y1="8" x2="15.5" y2="8" />
      <line x1="8.5" y1="12" x2="15.5" y2="12" />
      <line x1="8.5" y1="16" x2="12.5" y2="16" />
    </>
  ),
  sliders: (
    <>
      <line x1="4" y1="7" x2="13" y2="7" />
      <line x1="17" y1="7" x2="20" y2="7" />
      <circle cx="15" cy="7" r="2" />
      <line x1="4" y1="17" x2="7" y2="17" />
      <line x1="11" y1="17" x2="20" y2="17" />
      <circle cx="9" cy="17" r="2" />
    </>
  ),
  bell: (
    <>
      <path d="M6 9a6 6 0 0 1 12 0c0 6 2.5 8 2.5 8h-17S6 15 6 9z" />
      <path d="M10 20.5a2.2 2.2 0 0 0 4 0" />
    </>
  ),
  calendar: (
    <>
      <rect x="3.5" y="5" width="17" height="15.5" rx="2.5" />
      <line x1="3.5" y1="10" x2="20.5" y2="10" />
      <line x1="8" y1="3" x2="8" y2="7" />
      <line x1="16" y1="3" x2="16" y2="7" />
    </>
  ),
  users: (
    <>
      <circle cx="9" cy="8" r="3.5" />
      <path d="M2.5 20a6.5 6.5 0 0 1 13 0" />
      <path d="M16 4.6a3.5 3.5 0 0 1 0 6.8" />
      <path d="M18 14.2a6.5 6.5 0 0 1 3.5 5.8" />
    </>
  ),
  pin: (
    <>
      <path d="M19 10c0 5.5-7 11-7 11s-7-5.5-7-11a7 7 0 0 1 14 0z" />
      <circle cx="12" cy="10" r="2.5" />
    </>
  ),
  ticket: (
    <>
      <path d="M3 8.5V7a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v1.5a3.5 3.5 0 0 0 0 7V17a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-1.5a3.5 3.5 0 0 0 0-7z" />
      <line x1="14" y1="5" x2="14" y2="7" />
      <line x1="14" y1="11" x2="14" y2="13" />
      <line x1="14" y1="17" x2="14" y2="19" />
    </>
  ),
  timer: (
    <>
      <circle cx="12" cy="13.5" r="7.5" />
      <polyline points="12 10 12 13.5 14.5 15" />
      <line x1="9.5" y1="3" x2="14.5" y2="3" />
    </>
  ),
  arrow: (
    <>
      <line x1="4.5" y1="12" x2="19" y2="12" />
      <polyline points="13 6 19 12 13 18" />
    </>
  ),
  search: (
    <>
      <circle cx="10.5" cy="10.5" r="6.5" />
      <line x1="15.5" y1="15.5" x2="20.5" y2="20.5" />
    </>
  ),
  spinner: <path d="M20.5 12a8.5 8.5 0 1 1-6-8.1" />,
  send: (
    <>
      <path d="M21 3 10.5 13.5" />
      <path d="M21 3 14.5 21l-4-7.5L3 9.5 21 3z" />
    </>
  ),
  camera: (
    <>
      <path d="M4 8h3l1.6-2.5h6.8L17 8h3a1.5 1.5 0 0 1 1.5 1.5v9A1.5 1.5 0 0 1 20 20H4a1.5 1.5 0 0 1-1.5-1.5v-9A1.5 1.5 0 0 1 4 8z" />
      <circle cx="12" cy="13.5" r="3.5" />
    </>
  ),
  image: (
    <>
      <rect x="3" y="4" width="18" height="16" rx="2.5" />
      <circle cx="8.5" cy="9.5" r="1.5" />
      <path d="m21 16-5-5L5 20" />
    </>
  ),
  sparkle: (
    <>
      <path d="M11 3.5 13 9l5.5 2L13 13l-2 5.5L9 13l-5.5-2L9 9l2-5.5z" />
      <path d="M19 15.5v4M17 17.5h4" />
    </>
  ),
  alert: (
    <>
      <path d="M12 4 21 19.5H3L12 4z" />
      <line x1="12" y1="10" x2="12" y2="14" />
      <line x1="12" y1="17" x2="12" y2="17.1" />
    </>
  ),
  "chevron-left": <polyline points="15 5 8 12 15 19" />,
  plus: (
    <>
      <line x1="12" y1="5" x2="12" y2="19" />
      <line x1="5" y1="12" x2="19" y2="12" />
    </>
  ),
};

export function Icon({
  name,
  className = "h-5 w-5",
}: {
  name: string;
  className?: string;
}) {
  return (
    <svg
      viewBox="0 0 24 24"
      className={className}
      fill="none"
      stroke="currentColor"
      strokeWidth={2}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden
    >
      {shapes[name] ?? shapes.info}
    </svg>
  );
}
