-- Xác nhận bill (quyết định 03/12): ai trả (quỹ hay tiền túi) thì gửi bill, mọi người có tên trong bill xác nhận.
-- "Đúng" / "Tôi không dùng" (bỏ phần của mình, chia lại cho người còn lại) / "Bill sai" (mở phiếu cả nhóm: giữ bill,
-- bỏ phần người báo sai, hoặc người gửi tự chịu). 6 giờ chưa bấm thì hỏi lại, 12 giờ chưa bấm coi như đồng ý.
-- Bill chỉ tính vào số dư khi đã chốt xác nhận. Bill cũ và khoản quỹ tự mua / quẹt chung không cần xác nhận.
ALTER TABLE expenses
    ADD COLUMN needs_confirm     BOOLEAN NOT NULL DEFAULT false,
    ADD COLUMN confirm_until_sim TIMESTAMPTZ,
    ADD COLUMN confirmed_at_sim  TIMESTAMPTZ;

CREATE TABLE bill_confirms (
    expense_id UUID NOT NULL REFERENCES expenses(id) ON DELETE CASCADE,
    user_id    UUID NOT NULL REFERENCES users(id),
    answer     TEXT NOT NULL CHECK (answer IN ('ok', 'not_mine', 'wrong')),
    note       TEXT,
    at_sim     TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (expense_id, user_id)
);

ALTER TABLE votes DROP CONSTRAINT votes_subject_check,
    ADD CONSTRAINT votes_subject_check CHECK (subject IN ('plan', 'destination', 'expense', 'purchase', 'shortfall',
        'pact_change', 'transparent_off', 'replacement', 'rebalance', 'buffer', 'package', 'plan_change', 'bill'));
