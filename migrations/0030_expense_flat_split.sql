-- Chia đều nguyên số tiền bill, bỏ qua danh sách món (quyết định 03/12): chủ quỹ / người gửi bấm "Chia đều cho cả nhóm"
-- cho bill không chia được (món đọc thiếu, tổng món lệch số tiền). Món vẫn giữ trong DB, chỉ không dùng để chia.
ALTER TABLE expenses DROP CONSTRAINT expenses_split_check,
    ADD CONSTRAINT expenses_split_check CHECK (split IN ('equal', 'items', 'flat'));
