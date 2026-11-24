"""Sinh dữ liệu tổng hợp cho Hộ Vệ: lịch sử chuyển tiền + giao dịch có nhãn (bình thường / lỗi cài vào).

Toàn bộ là dữ liệu giả, sinh bằng seed cố định (khai báo trong README theo thể lệ).

    python gen_history.py --users 200 --out out/labeled.jsonl

Mỗi dòng đầu ra khớp đầu vào của CLI Rust `guardian-features`:
    {"draft": {...}, "history": [...], "label": "normal" | "extra_zero" | "lookalike" | "transposition" | "duplicate"}
"""

from __future__ import annotations

import argparse
import json
import random
import uuid
from dataclasses import dataclass
from pathlib import Path

HO = ["Nguyễn", "Trần", "Lê", "Phạm", "Hoàng", "Huỳnh", "Phan", "Vũ", "Võ", "Đặng"]
DEM = ["Văn", "Thị", "Hữu", "Minh", "Ngọc", "Thanh", "Quốc", "Thu"]
# Các cặp tên dễ nhầm: mục tiêu chính của tín hiệu name_lookalike.
TEN_CAP = [("An", "Anh"), ("Hùng", "Hưng"), ("Thủy", "Thúy"), ("Linh", "Lình"), ("Tâm", "Tầm"), ("Long", "Lọng"), ("Hà", "Hạ")]
TEN_KHAC = ["Bình", "Cường", "Dũng", "Giang", "Khoa", "Mai", "Nam", "Phúc", "Quân", "Trang", "Vy", "Yến"]
MUC_TIEN = [100_000, 150_000, 200_000, 300_000, 500_000, 1_000_000, 1_500_000, 2_000_000, 3_000_000, 5_000_000]

LABELS = ("normal", "extra_zero", "lookalike", "transposition", "duplicate")


@dataclass
class Contact:
    account: str
    number: str
    name: str
    usual: int


def phone(rng: random.Random) -> str:
    return "09" + "".join(str(rng.randint(0, 9)) for _ in range(8))


def transpose(number: str, rng: random.Random) -> str:
    i = rng.randint(2, len(number) - 2)
    chars = list(number)
    chars[i], chars[i + 1] = chars[i + 1], chars[i]
    out = "".join(chars)
    return out if out != number else number[:-1] + str((int(number[-1]) + 1) % 10)


def make_contacts(rng: random.Random) -> list[Contact]:
    contacts = []
    for _ in range(rng.randint(5, 15)):
        if rng.random() < 0.4:
            ten = rng.choice(TEN_CAP)[0]
        else:
            ten = rng.choice(TEN_KHAC)
        contacts.append(Contact(str(uuid.UUID(int=rng.getrandbits(128))), phone(rng), f"{rng.choice(HO)} {rng.choice(DEM)} {ten}", rng.choice(MUC_TIEN)))
    return contacts


def make_history(rng: random.Random, contacts: list[Contact], months: int = 6) -> list[dict]:
    history = []
    for c in contacts:
        for _ in range(rng.randint(1, months * 2)):
            noise = rng.choice([1.0, 1.0, 1.0, 0.9, 1.1, 1.2])
            history.append({
                "to_account": c.account,
                "to_account_number": c.number,
                "to_name": c.name,
                "amount": max(1_000, int(round(c.usual * noise, -3))),
                "minutes_ago": rng.randint(60 * 24, 60 * 24 * 30 * months),
            })
    return history


def draft_for(label: str, rng: random.Random, contacts: list[Contact], history: list[dict]) -> tuple[dict, list[dict]]:
    c = rng.choice(contacts)
    base = {"to_account": c.account, "to_account_number": c.number, "to_name": c.name, "amount": c.usual, "memo": ""}
    if label == "normal":
        base["amount"] = max(1_000, int(round(c.usual * rng.choice([0.8, 1.0, 1.0, 1.2, 1.5]), -3)))
    elif label == "extra_zero":
        base["amount"] = c.usual * rng.choice([10, 100])
    elif label == "lookalike":
        pairs = [p for p in TEN_CAP if c.name.endswith(" " + p[0])]
        wrong = pairs[0][1] if pairs else c.name.split()[-1] + "h"
        base.update(to_account=str(uuid.UUID(int=rng.getrandbits(128))), to_account_number=phone(rng),
                    to_name=" ".join(c.name.split()[:-1] + [wrong]))
    elif label == "transposition":
        base.update(to_account=str(uuid.UUID(int=rng.getrandbits(128))), to_account_number=transpose(c.number, rng),
                    to_name=f"{rng.choice(HO)} {rng.choice(DEM)} {rng.choice(TEN_KHAC)}")
    elif label == "duplicate":
        history = history + [{"to_account": c.account, "to_account_number": c.number, "to_name": c.name,
                              "amount": c.usual, "minutes_ago": rng.randint(1, 8)}]
    else:
        raise ValueError(label)
    return base, history


def generate(users: int, seed: int, error_rate: float = 0.12) -> list[dict]:
    rng = random.Random(seed)
    rows = []
    for _ in range(users):
        contacts = make_contacts(rng)
        history = make_history(rng, contacts)
        for _ in range(25):
            label = "normal" if rng.random() > error_rate else rng.choice(LABELS[1:])
            draft, hist = draft_for(label, rng, contacts, history)
            rows.append({"draft": draft, "history": hist, "label": label})
    return rows


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--users", type=int, default=200)
    ap.add_argument("--seed", type=int, default=20261123)
    ap.add_argument("--out", type=Path, default=Path("out/labeled.jsonl"))
    args = ap.parse_args()
    rows = generate(args.users, args.seed)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with args.out.open("w", encoding="utf-8") as f:
        for r in rows:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")
    counts = {lab: sum(r["label"] == lab for r in rows) for lab in LABELS}
    print(f"wrote {len(rows)} rows to {args.out}: {counts}")


if __name__ == "__main__":
    main()
