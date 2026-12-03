-- Vé của tôi và khiếu nại hoàn tiền (quyết định 03/12).
-- Quỹ đủ tiền → chủ quỹ xác nhận 1 lần, agent mua hết các món đặt được; mỗi món mua xong xuất vé điện tử riêng cho
-- từng người đi (mã đặt chỗ, ghế / phòng, ngày dùng; GIẢ LẬP). Sự cố (hủy chuyến, trễ > 3 giờ, đóng cửa) → agent tự
-- khiếu nại nhà cung cấp; được duyệt thì tiền hoàn về quỹ, vé đánh dấu đã hoàn.

CREATE TABLE tickets (
    id             UUID PRIMARY KEY,
    fund_id        UUID NOT NULL REFERENCES funds(id) ON DELETE CASCADE,
    plan_item_id   UUID NOT NULL REFERENCES plan_items(id) ON DELETE CASCADE,
    user_id        UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    -- flight / train / bus / stay / ticket (theo danh mục).
    kind           TEXT NOT NULL,
    title          TEXT NOT NULL,
    -- Mã đặt chỗ chung của món (một booking), ghế / phòng / số vé riêng từng người.
    booking_code   TEXT NOT NULL,
    seat           TEXT,
    valid_on       TIMESTAMPTZ,
    status         TEXT NOT NULL DEFAULT 'valid' CHECK (status IN ('valid', 'refunded')),
    created_at_sim TIMESTAMPTZ NOT NULL
);
CREATE INDEX tickets_fund_user ON tickets (fund_id, user_id);

CREATE TABLE complaints (
    id             UUID PRIMARY KEY,
    fund_id        UUID NOT NULL REFERENCES funds(id) ON DELETE CASCADE,
    plan_item_id   UUID NOT NULL REFERENCES plan_items(id) ON DELETE CASCADE,
    -- cancelled = hủy chuyến / dịch vụ; delayed = trễ > 3 giờ; closed = điểm đóng cửa ngày đi.
    incident       TEXT NOT NULL CHECK (incident IN ('cancelled', 'delayed', 'closed')),
    code           TEXT NOT NULL,
    amount         BIGINT NOT NULL CHECK (amount >= 0),
    status         TEXT NOT NULL DEFAULT 'filed' CHECK (status IN ('filed', 'refunded')),
    created_at_sim TIMESTAMPTZ NOT NULL,
    resolved_at_sim TIMESTAMPTZ
);
CREATE UNIQUE INDEX complaints_one_per_item ON complaints (plan_item_id);
