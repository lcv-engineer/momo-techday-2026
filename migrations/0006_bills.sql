-- Bill (BL §6.5, §7.6; TS §13): ảnh ở S3 hoặc bytea, đọc bill bất đồng bộ, chia bằng domain::bill.

-- Ảnh nằm ở S3 (`s3_key`) hoặc trong Postgres (`bytes`, khi không đặt RECEIPTS_BUCKET).
-- extract_state: reading = đang đọc; ai = đọc được; fallback = không đọc được (nhập tay); manual = đã sửa tay.
ALTER TABLE receipts
    ALTER COLUMN bytes DROP NOT NULL,
    ADD COLUMN s3_key TEXT,
    ADD COLUMN extract_state TEXT NOT NULL DEFAULT 'reading'
        CHECK (extract_state IN ('reading', 'ai', 'fallback', 'manual')),
    ADD CONSTRAINT receipts_has_image CHECK (bytes IS NOT NULL OR s3_key IS NOT NULL);

-- Phần phụ và tổng in trên bill; `amount` là số người dùng nhập (đã trả).
-- claims_closed_at_sim: claim_timeout đã chạy, món chưa ai nhận chia đều cho người có mặt.
ALTER TABLE expenses
    ADD COLUMN vat BIGINT NOT NULL DEFAULT 0 CHECK (vat >= 0),
    ADD COLUMN service BIGINT NOT NULL DEFAULT 0 CHECK (service >= 0),
    ADD COLUMN discount BIGINT NOT NULL DEFAULT 0 CHECK (discount >= 0),
    ADD COLUMN receipt_total BIGINT CHECK (receipt_total > 0),
    ADD COLUMN claims_closed_at_sim TIMESTAMPTZ,
    ADD COLUMN duplicate_of UUID REFERENCES expenses(id);
ALTER TABLE expenses DROP CONSTRAINT expenses_status_check;
ALTER TABLE expenses ADD CONSTRAINT expenses_status_check
    CHECK (status IN ('draft', 'voting', 'approved', 'rejected', 'paid', 'contested', 'cancelled'));

-- Thứ tự món như trên bill.
ALTER TABLE expense_items ADD COLUMN pos INT NOT NULL DEFAULT 0;

-- "t không uống bia": người này không chia món này.
CREATE TABLE item_exclusions (
    item_id UUID NOT NULL REFERENCES expense_items(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id),
    PRIMARY KEY (item_id, user_id)
);
