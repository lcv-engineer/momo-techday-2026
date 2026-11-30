-- Báo "đủ tiền đặt" mỗi hạng mục một lần (BL §7.5): worker ghi thời điểm đã báo.
ALTER TABLE plan_items ADD COLUMN ready_notified_at TIMESTAMPTZ;
