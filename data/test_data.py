import numpy as np

from gen_history import LABELS, generate, transpose
from train_guardian import pick_threshold


def test_generation_is_deterministic():
    assert generate(3, seed=1) == generate(3, seed=1)


def test_every_label_appears_and_drafts_are_valid():
    rows = generate(40, seed=2)
    assert {r["label"] for r in rows} == set(LABELS)
    for r in rows:
        assert r["draft"]["amount"] > 0
        assert r["history"], "mỗi người dùng phải có lịch sử"


def test_extra_zero_is_far_above_usual():
    rows = [r for r in generate(40, seed=3) if r["label"] == "extra_zero"]
    assert rows
    for r in rows:
        past = [h["amount"] for h in r["history"] if h["to_account"] == r["draft"]["to_account"]]
        assert r["draft"]["amount"] >= 8 * float(np.median(past))


def test_transpose_changes_number_but_keeps_length():
    import random

    a = "0912345678"
    for seed in range(20):
        b = transpose(a, random.Random(seed))
        assert b != a and len(b) == len(a)


def test_threshold_respects_false_alarm_budget():
    scores = np.linspace(0, 1, 101)
    y = np.zeros(101, dtype=int)
    t = pick_threshold(scores, y, max_false_alarm=0.03)
    assert (scores >= t).mean() <= 0.04
