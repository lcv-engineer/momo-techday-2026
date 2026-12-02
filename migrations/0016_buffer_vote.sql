-- Biểu quyết mức dự phòng (quyết định 02/12): mở cùng lúc với phiếu kế hoạch, phương án 5% / 10% / 20%
-- (a, b, c) và một mức chủ quỹ tự điền 0–30% (d). Mức thắng mới tính dự toán và mức góp; quỹ chỉ lập khi
-- kế hoạch đã thông qua và đã có mức dự phòng.

ALTER TABLE votes DROP CONSTRAINT votes_subject_check,
    ADD CONSTRAINT votes_subject_check CHECK (subject IN ('plan', 'destination', 'expense', 'purchase', 'shortfall',
        'pact_change', 'transparent_off', 'replacement', 'rebalance', 'buffer'));

ALTER TABLE ballots DROP CONSTRAINT ballots_choice_check,
    ADD CONSTRAINT ballots_choice_check CHECK (choice IN ('yes', 'no', 'a', 'b', 'c', 'd'));
