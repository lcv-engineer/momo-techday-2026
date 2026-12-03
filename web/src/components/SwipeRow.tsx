"use client";

import { type ReactNode, useRef, useState } from "react";

import { Icon } from "@/components/Icon";

/** Rộng phần nút lộ ra khi vuốt (px). */
const ACTION_W = 96;

/**
 * Vuốt sang trái để lộ một nút hành động bên phải (như danh sách trên iOS / Android), quyết định 03/12: dùng cho
 * "Đổi địa điểm" trong lịch trình. Chạy bằng ngón tay và bằng kéo chuột. Vuốt quá nửa nút thì giữ mở, không thì
 * trả về; bấm ra ngoài phần nút thì đóng.
 */
export function SwipeRow({
  children,
  label,
  icon = "sliders",
  onAction,
  disabled,
}: {
  children: ReactNode;
  label: string;
  icon?: string;
  onAction: () => void;
  disabled?: boolean;
}) {
  const [x, setX] = useState(0);
  const [drag, setDrag] = useState(false);
  const start = useRef<{
    px: number;
    py: number;
    x: number;
    moved: boolean;
  } | null>(null);

  if (disabled) return <>{children}</>;

  const down = (e: React.PointerEvent) => {
    start.current = { px: e.clientX, py: e.clientY, x, moved: false };
  };
  const move = (e: React.PointerEvent) => {
    const s = start.current;
    if (!s) return;
    const dx = e.clientX - s.px;
    const dy = e.clientY - s.py;
    // Cuộn dọc thì nhường cho trang.
    if (!s.moved && Math.abs(dy) > Math.abs(dx)) {
      start.current = null;
      return;
    }
    if (!s.moved && Math.abs(dx) < 6) return;
    if (!s.moved) {
      s.moved = true;
      setDrag(true);
      (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    }
    setX(Math.max(-ACTION_W - 24, Math.min(0, s.x + dx)));
  };
  const up = () => {
    const s = start.current;
    start.current = null;
    setDrag(false);
    if (!s?.moved) {
      if (x !== 0) setX(0);
      return;
    }
    setX((v) => (v < -ACTION_W / 2 ? -ACTION_W : 0));
  };

  return (
    <div className="relative overflow-hidden rounded-lg">
      <button
        className="absolute inset-y-0 right-0 flex flex-col items-center justify-center gap-1 bg-brand-600 text-[11px] font-semibold text-white"
        style={{ width: ACTION_W }}
        onClick={() => {
          setX(0);
          onAction();
        }}
        tabIndex={x === 0 ? -1 : 0}
        aria-hidden={x === 0}
      >
        <Icon name={icon} className="h-5 w-5" />
        {label}
      </button>
      <div
        className={`relative touch-pan-y select-none bg-white [&_img]:pointer-events-none ${drag ? "" : "transition-transform duration-200"}`}
        style={{ transform: `translateX(${x}px)` }}
        onPointerDown={down}
        onPointerMove={move}
        onPointerUp={up}
        onPointerCancel={up}
      >
        {children}
      </div>
    </div>
  );
}
