-- Rút khỏi chuyến (BL §7.3, quyết định 30/11).
-- Số đã hoàn cho người rút; bảng số dư tất toán tính số này vào phần đã tiêu của họ.
CREATE TABLE trip_leaves (
    fund_id UUID NOT NULL REFERENCES funds(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id),
    refund  BIGINT NOT NULL CHECK (refund >= 0),
    tx_id   UUID REFERENCES transactions(id),
    at_sim  TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (fund_id, user_id)
);

-- Seed Đà Lạt (quyết định 30/11): vé xe trả lại được từng suất; homestay và vé tham quan không hoàn.
UPDATE service_catalog SET refundable = true WHERE id = '00000000-0000-4000-8000-00000000da01';

-- Vote chọn phương án (cách bù tiền sau khi có người rút): options = [{key, label, ...}],
-- phiếu ghi key của phương án; result = key thắng.
ALTER TABLE votes ADD COLUMN options JSONB, ADD COLUMN result TEXT;
ALTER TABLE votes DROP CONSTRAINT votes_subject_check,
    ADD CONSTRAINT votes_subject_check CHECK (subject IN ('plan', 'destination', 'expense', 'purchase', 'shortfall',
                                                         'pact_change', 'transparent_off', 'replacement', 'rebalance'));
ALTER TABLE ballots DROP CONSTRAINT ballots_choice_check,
    ADD CONSTRAINT ballots_choice_check CHECK (choice IN ('yes', 'no', 'a', 'b', 'c'));
