-- Tất toán (BL §6.7, §7.7): hạn xác nhận bảng số dư; bấm "Gửi lại bảng" thì đặt hạn mới.
ALTER TABLE funds ADD COLUMN settle_until_sim TIMESTAMPTZ;
-- Kỳ góp phần còn thiếu khi tất toán (người số dư âm, hoặc chủ quỹ nộp lại tiền mặt đang giữ).
ALTER TABLE periods ADD COLUMN shortfall BOOLEAN NOT NULL DEFAULT false;
