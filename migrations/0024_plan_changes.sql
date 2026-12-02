-- Đổi kế hoạch bằng chat (quyết định 02/12): ai trong nhóm cũng nhắn đổi được (vd. đổi vé xe giường nằm); agent hỏi
-- lại đổi sang gì, rồi mở phiếu cho cả nhóm. Phần đổi đã tính giá sẵn lúc mở phiếu; phiếu qua thì áp đúng phần này.

ALTER TABLE votes DROP CONSTRAINT votes_subject_check,
    ADD CONSTRAINT votes_subject_check CHECK (subject IN ('plan', 'destination', 'expense', 'purchase', 'shortfall',
        'pact_change', 'transparent_off', 'replacement', 'rebalance', 'buffer', 'package', 'plan_change'));

CREATE TABLE plan_changes (
    id             UUID PRIMARY KEY,
    fund_id        UUID NOT NULL REFERENCES funds(id) ON DELETE CASCADE,
    proposer_id    UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    summary        TEXT NOT NULL,
    -- Hạng mục bỏ (plan_items.id) và dòng thêm [{category, name, catalog_id, amount}].
    remove_ids     UUID[] NOT NULL,
    add_lines      JSONB NOT NULL,
    -- Lịch trình mới (đổi vé thì giờ lên xe / tàu / máy bay đổi); NULL = giữ lịch trình.
    plan_days      JSONB,
    status         TEXT NOT NULL DEFAULT 'voting' CHECK (status IN ('voting', 'applied', 'rejected', 'stale')),
    created_at_sim TIMESTAMPTZ NOT NULL
);
CREATE INDEX plan_changes_fund ON plan_changes (fund_id);
