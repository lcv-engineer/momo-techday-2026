"""Sinh docs/architecture.svg cho README: sơ đồ prod + luồng tin nhắn agent, hoạt ảnh CSS (GitHub không chạy JS).

Chạy: python scripts/architecture_svg.py   (ghi đè docs/architecture.svg)
Đổi khối ở N, đổi bước ở STEPS, rồi chạy lại.
"""
import sys

OUT = sys.argv[1] if len(sys.argv) > 1 else "docs/architecture.svg"
W, BW, BH = 980, 270, 64
XS = [90, 390, 690]          # x cột (chừa lề trái cho đường vòng)
YS = [70, 175, 280, 385, 490]  # y hàng
H = 640

N = {  # key: (tên, phụ, cột, hàng, kiểu)
    "web": ("Trình duyệt · Next.js", "web/src", 0, 0, ""),
    "pay": ("/pay · /shop", "điện thoại thật quét QR", 1, 0, ""),
    "tun": ("Cloudflare Tunnel", "cloudflared", 2, 0, "aws"),
    "api": ("api · Axum", "crates/api", 0, 1, ""),
    "wrk": ("worker · Tokio", "crates/worker", 1, 1, ""),
    "lam": ("Lambda đọc bill", "crates/receipt-lambda", 2, 1, "aws"),
    "ai": ("ai · AI gateway", "crates/ai · 6 agent", 0, 2, ""),
    "cl": ("Claude", "Anthropic API · chỉ trả JSON", 1, 2, "ext"),
    "s3": ("S3", "ảnh hóa đơn", 2, 2, "aws"),
    "st": ("store · SQLx", "crates/store", 0, 3, ""),
    "dom": ("domain · luật thuần", "crates/domain · có test", 1, 3, ""),
    "ddb": ("DynamoDB", "đếm tần suất · kết quả bill", 2, 3, "aws"),
    "pg": ("Postgres 16 (RDS)", "nơi duy nhất giữ tiền", 0, 4, ""),
    "sm": ("Secrets Manager", "DATABASE_URL, API key", 1, 4, "aws"),
}

STEPS = [
    ("web", "Người dùng nhắn: “Đi Đà Lạt 3 ngày, 3tr/người”"),
    ("tun", "Qua Cloudflare Tunnel vào EC2 (không mở cổng vào)"),
    ("api", "POST /agent/message: lưu câu trước khi gọi AI"),
    ("st", "store ghi bảng messages"),
    ("pg", "Câu đã nằm trong Postgres"),
    ("ai", "Router xếp câu vào một ý định cố định"),
    ("cl", "Claude trả JSON đúng schema; lỗi → câu mẫu"),
    ("dom", "Guard: số tiền AI trả về phải có trong câu gốc"),
    ("api", "Code dựng proposal, không tự đổi tiền"),
    ("web", "Người dùng bấm xác nhận (hoặc cả nhóm biểu quyết)"),
    ("api", "proposals.rs thực thi"),
    ("st", "execute_transfer: 2 bút toán tổng 0, chống trùng"),
    ("pg", "Tiền đổi trong sổ cái"),
]
STEP = 1.3
HOLD = 3.0
T = len(STEPS) * STEP + HOLD


def pct(t):
    return f"{max(0, min(100, t / T * 100)):.2f}%"


def box(k):
    _, _, c, r, _ = N[k]
    return XS[c], YS[r]


def edge(a, b):
    ax, ay = box(a)
    bx, by = box(b)
    ca, ra = N[a][2], N[a][3]
    cb, rb = N[b][2], N[b][3]
    if ra == rb:  # cùng hàng: vòng phía trên
        y = ay
        x1, x2 = (ax + BW, bx) if ax < bx else (ax, bx + BW)
        if abs(ca - cb) == 1:
            return f"M{x1},{y + BH/2} L{x2},{y + BH/2}"
        return f"M{ax + BW/2},{y} C{ax + BW/2},{y - 50} {bx + BW/2},{y - 50} {bx + BW/2},{y}"
    if ca == cb:  # cùng cột
        x = ax
        y1, y2 = (ay + BH, by) if ay < by else (ay, by + BH)
        if abs(ra - rb) == 1:
            return f"M{x + BW/2},{y1} L{x + BW/2},{y2}"
        ym1, ym2 = ay + BH / 2, by + BH / 2
        return f"M{x},{ym1} C{x - 60},{ym1} {x - 60},{ym2} {x},{ym2}"
    # khác hàng khác cột: từ cạnh dưới/trên tới cạnh đối diện
    x1, x2 = ax + BW / 2, bx + BW / 2
    y1, y2 = (ay + BH, by) if ay < by else (ay, by + BH)
    my = (y1 + y2) / 2
    return f"M{x1},{y1} C{x1},{my} {x2},{my} {x2},{y2}"


css = [f"""
svg{{font-family:-apple-system,"Segoe UI",Roboto,"Helvetica Neue",Arial,sans-serif}}
.bg{{fill:#ffffff}}.n{{fill:#fbf6f9;stroke:#e5d3dc;stroke-width:2}}.n.aws{{fill:#fff4e0}}.n.ext{{fill:none;stroke-dasharray:6 5}}
.t{{fill:#1b1016;font-size:16px;font-weight:700}}.s{{fill:#6b5a63;font-size:13px}}.aws+text+text{{fill:#8a4b00}}
.e{{fill:none;stroke:#a50064;stroke-width:3;stroke-linecap:round;opacity:0}}
.h{{fill:none;stroke:#a50064;stroke-width:4;opacity:0}}
.cap{{fill:#1b1016;font-size:17px;font-weight:700;opacity:0}}.num{{fill:#a50064;font-size:15px;font-weight:700;opacity:0}}
.title{{fill:#a50064;font-size:15px;font-weight:700}}.leg{{fill:#6b5a63;font-size:13px}}
@media (prefers-color-scheme:dark){{.bg{{fill:#0d1117}}.n{{fill:#1d0f19;stroke:#3a2532}}.n.aws{{fill:#2c2010}}.n.ext{{fill:none}}
.t{{fill:#f6eef2}}.s{{fill:#b9a6b0}}.aws+text+text{{fill:#ffc36b}}.cap{{fill:#f6eef2}}.e,.h{{stroke:#ff4fa8}}.num,.title{{fill:#ff7ac0}}.leg{{fill:#b9a6b0}}}}
"""]

body = []
# đường đi
for i in range(1, len(STEPS)):
    a, b = STEPS[i - 1][0], STEPS[i][0]
    t0 = i * STEP
    name = f"e{i}"
    css.append(
        f"@keyframes {name}{{0%,{pct(t0 - 0.01)}{{opacity:0;stroke-dashoffset:1}}"
        f"{pct(t0)}{{opacity:1;stroke-dashoffset:1}}{pct(t0 + 0.6)}{{opacity:1;stroke-dashoffset:0}}"
        f"{pct(t0 + STEP)}{{opacity:.35;stroke-dashoffset:0}}{pct(T - 0.4)}{{opacity:.35;stroke-dashoffset:0}}100%{{opacity:0}}}}"
        f".{name}{{stroke-dasharray:1;animation:{name} {T}s linear infinite}}"
    )
    body.append(f'<path class="e {name}" pathLength="1" d="{edge(a, b)}"/>')

# khối
for k, (t, s, c, r, kind) in N.items():
    x, y = XS[c], YS[r]
    body.append(f'<rect class="n {kind}" x="{x}" y="{y}" width="{BW}" height="{BH}" rx="12"/>')
    body.append(f'<text class="t" x="{x + 16}" y="{y + 27}">{t}</text>')
    body.append(f'<text class="s" x="{x + 16}" y="{y + 48}">{s}</text>')

# viền sáng khối đang chạy + chú thích
for i, (k, cap) in enumerate(STEPS):
    x, y = box(k)
    t0, t1 = i * STEP, (i + 1) * STEP
    last = i == len(STEPS) - 1
    end = T - 0.4 if last else t1
    name = f"h{i}"
    css.append(
        f"@keyframes {name}{{0%,{pct(t0 - 0.01)}{{opacity:0}}{pct(t0)},{pct(end - 0.01)}{{opacity:1}}{pct(end)},100%{{opacity:0}}}}"
        f".{name}{{animation:{name} {T}s step-end infinite}}"
    )
    body.append(f'<rect class="h {name}" x="{x - 4}" y="{y - 4}" width="{BW + 8}" height="{BH + 8}" rx="15"/>')
    body.append(f'<text class="num {name}" x="90" y="{H - 52}">Bước {i + 1}/{len(STEPS)}</text>')
    body.append(f'<text class="cap {name}" x="190" y="{H - 52}">{cap}</text>')

css.append("@media (prefers-reduced-motion:reduce){.e,.h,.cap,.num{animation:none!important}.e{opacity:.6}"
           f".h{len(STEPS)-1},.num.h{len(STEPS)-1},.cap.h{len(STEPS)-1}{{opacity:1}}}}")

svg = f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}" role="img" aria-labelledby="tt">
<title id="tt">Kiến trúc Thủ quỹ AI trên prod và đường đi của một tin nhắn agent</title>
<style>{''.join(css)}</style>
<rect class="bg" width="{W}" height="{H}"/>
{chr(10).join(body)}
<text class="leg" x="90" y="{H - 22}">Prod: một EC2 chạy api, worker, web bằng Docker Compose · ô vàng: dịch vụ AWS · ô nét đứt: ngoài hệ thống</text>
</svg>
"""
open(OUT, "w", encoding="utf-8").write(svg)
print(OUT, len(svg), "bytes,", round(T, 1), "s/loop")
