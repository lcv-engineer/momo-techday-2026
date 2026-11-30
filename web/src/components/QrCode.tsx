"use client";

import QRCode from "qrcode";
import { useEffect, useState } from "react";

/** QR vẽ ngay trên trình duyệt (thư viện `qrcode`), không gửi dữ liệu đi đâu. */
export function QrCode({ value, size = 160 }: { value: string; size?: number }) {
  const [src, setSrc] = useState<string | null>(null);
  useEffect(() => {
    let alive = true;
    QRCode.toDataURL(value, { margin: 1, width: size })
      .then((url) => alive && setSrc(url))
      .catch(() => alive && setSrc(null));
    return () => {
      alive = false;
    };
  }, [value, size]);
  if (!src) return <div style={{ width: size, height: size }} className="rounded bg-neutral-100" />;
  // eslint-disable-next-line @next/next/no-img-element
  return <img src={src} width={size} height={size} alt="Mã QR góp quỹ" className="rounded" />;
}
