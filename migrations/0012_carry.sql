-- Tiền sang chuyến sau (BL §6.7, §7.7, §7.8; quyết định 30/11):
-- người có số dư dương tự chọn giữ cho chuyến sau (keep); người còn thiếu chọn trừ vào chuyến sau (defer),
-- chỉ được khi tiền người khác giữ lại đủ bù. amount ghi lúc tất toán.
CREATE TABLE carry_choices (
    fund_id UUID NOT NULL REFERENCES funds(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id),
    kind    TEXT NOT NULL CHECK (kind IN ('keep', 'defer')),
    amount  BIGINT CHECK (amount > 0),
    PRIMARY KEY (fund_id, user_id)
);
-- Quỹ cũ đã chuyển phần giữ lại sang quỹ chuyến sau.
ALTER TABLE funds ADD COLUMN carried_to UUID REFERENCES funds(id);
-- Ở quỹ chuyến sau: + tiền mang sang, − phần trừ vào chuyến này; dùng khi mở kỳ góp 1.
ALTER TABLE fund_members ADD COLUMN carry BIGINT NOT NULL DEFAULT 0;
-- Nguồn tiền "mang từ chuyến trước" (không có giao dịch mới: tiền đã chuyển cùng lúc tạo quỹ).
ALTER TABLE payments DROP CONSTRAINT payments_source_check;
ALTER TABLE payments ADD CONSTRAINT payments_source_check
    CHECK (source IN ('wallet', 'bank_qr', 'cash', 'bnpl_sim', 'carry'));
