"use client";

import { useEffect, useRef } from "react";

/** Site key Turnstile, nhúng lúc build; trống thì không hiện widget (api cũng không đòi token). */
export const TURNSTILE_SITE_KEY = process.env.NEXT_PUBLIC_TURNSTILE_SITE_KEY ?? "";

type TurnstileApi = { render: (el: HTMLElement, opts: Record<string, unknown>) => string; remove: (id: string) => void };

/**
 * Widget Cloudflare Turnstile cho trang không đăng nhập (`/pay`, `/shop`, TS §13). Token dùng một lần:
 * sau mỗi lần gửi, đổi `key` của component để lấy token mới.
 */
export function Turnstile({ onToken }: { onToken: (token: string | null) => void }) {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!TURNSTILE_SITE_KEY || !box.current) return;
    let id: string | null = null;
    const el = box.current;
    const draw = () => {
      const ts = (window as unknown as { turnstile?: TurnstileApi }).turnstile;
      if (!ts || id) return;
      id = ts.render(el, {
        sitekey: TURNSTILE_SITE_KEY,
        callback: (t: string) => onToken(t),
        "expired-callback": () => onToken(null),
      });
    };
    const src = "https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit";
    let script = document.querySelector<HTMLScriptElement>(`script[src="${src}"]`);
    if (!script) {
      script = document.createElement("script");
      script.src = src;
      script.async = true;
      document.head.appendChild(script);
    }
    script.addEventListener("load", draw);
    draw();
    return () => {
      script?.removeEventListener("load", draw);
      const ts = (window as unknown as { turnstile?: TurnstileApi }).turnstile;
      if (id && ts) ts.remove(id);
    };
  }, [onToken]);
  return TURNSTILE_SITE_KEY ? <div ref={box} className="mt-3" /> : null;
}
