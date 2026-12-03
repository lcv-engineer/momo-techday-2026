-- Khoản chi đã được hoàn tiền nhờ khiếu nại (quyết định 03/12): không còn tính vào phần đã tiêu khi tất toán, vì tiền
-- đã về lại quỹ. Thiếu trạng thái này thì tổng số dư lệch tiền quỹ đúng bằng số đã hoàn.
ALTER TABLE expenses DROP CONSTRAINT expenses_status_check;
ALTER TABLE expenses ADD CONSTRAINT expenses_status_check
    CHECK (status IN ('draft', 'voting', 'approved', 'rejected', 'paid', 'contested', 'cancelled', 'refunded'));
