"""Huấn luyện logistic regression cho Hộ Vệ và chọn ngưỡng theo mục tiêu cảnh báo thừa.

Quy trình:
    python gen_history.py --out out/labeled.jsonl
    cargo run -q -p domain --bin guardian-features < out/labeled.jsonl > out/features.jsonl
    python train_guardian.py --labeled out/labeled.jsonl --features out/features.jsonl --out out/guardian_weights.json

Chỉ chỉnh trên tập dev; số công bố trên bảng điểm lấy từ tập test (tech spec §7).
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path

import numpy as np
from sklearn.linear_model import LogisticRegression

MAX_FALSE_ALARM = 0.03


def load(labeled: Path, features: Path) -> tuple[np.ndarray, np.ndarray, list[str]]:
    labels = [json.loads(line)["label"] for line in labeled.open(encoding="utf-8")]
    vectors = [json.loads(line)["vector"] for line in features.open(encoding="utf-8")]
    if len(labels) != len(vectors):
        raise SystemExit(f"số dòng lệch nhau: {len(labels)} nhãn, {len(vectors)} vector")
    y = np.array([lab != "normal" for lab in labels], dtype=int)
    return np.array(vectors, dtype=float), y, labels


def pick_threshold(scores: np.ndarray, y: np.ndarray, max_false_alarm: float = MAX_FALSE_ALARM) -> float:
    """Ngưỡng nhỏ nhất sao cho tỷ lệ cảnh báo trên giao dịch bình thường ≤ max_false_alarm."""
    normal = np.sort(scores[y == 0])
    if len(normal) == 0:
        return 0.5
    idx = min(len(normal) - 1, int(np.ceil(len(normal) * (1 - max_false_alarm))))
    return float(normal[idx])


def split(n: int, seed: int = 7) -> tuple[np.ndarray, np.ndarray]:
    rng = np.random.default_rng(seed)
    idx = rng.permutation(n)
    cut = int(n * 0.7)
    return idx[:cut], idx[cut:]


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--labeled", type=Path, required=True)
    ap.add_argument("--features", type=Path, required=True)
    ap.add_argument("--out", type=Path, default=Path("out/guardian_weights.json"))
    args = ap.parse_args()

    x, y, labels = load(args.labeled, args.features)
    dev, test = split(len(y))
    model = LogisticRegression(class_weight="balanced", max_iter=1000).fit(x[dev], y[dev])
    threshold = pick_threshold(model.predict_proba(x[dev])[:, 1], y[dev])

    s_test = model.predict_proba(x[test])[:, 1]
    alert = s_test >= threshold
    y_test = y[test]
    report = {
        "false_alarm_rate": float(alert[y_test == 0].mean()) if (y_test == 0).any() else None,
        "recall": float(alert[y_test == 1].mean()) if (y_test == 1).any() else None,
        "recall_by_label": {
            lab: float(alert[[labels[i] == lab for i in test]].mean())
            for lab in sorted(set(labels) - {"normal"})
            if any(labels[i] == lab for i in test)
        },
        "n_test": int(len(test)),
    }
    weights = {"w": model.coef_[0].tolist(), "b": float(model.intercept_[0]), "threshold": threshold}
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(weights, indent=2), encoding="utf-8")
    (args.out.parent / "guardian_report.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
    print(json.dumps({"weights": weights, "test": report}, indent=2))


if __name__ == "__main__":
    main()
