-- Kho điểm đến + agent Tra cứu (quyết định 01/12): điểm đến chưa có dữ liệu thì agent tra web ở nền, code kiểm tra
-- giá có trên trang nguồn rồi lưu vào `service_catalog` / `price_estimates` để dùng lại cho mọi phiên.
--
-- `origin_kind`: 'seed' = người nhập (không bao giờ bị ghi đè), 'research' = agent tra, có `source_url`, tra lại sau
-- 30 ngày (dòng cũ chuyển `retired`, không xóa vì kế hoạch cũ còn tham chiếu).

ALTER TABLE service_catalog
    ADD COLUMN origin_kind   TEXT NOT NULL DEFAULT 'seed' CHECK (origin_kind IN ('seed', 'research')),
    ADD COLUMN source_url    TEXT,
    ADD COLUMN researched_at TIMESTAMPTZ,
    -- Xe khách: nơi xuất phát của giá này; NULL = dùng cho mọi nơi (seed Đà Lạt).
    ADD COLUMN from_place    TEXT;

ALTER TABLE price_estimates
    ADD COLUMN origin_kind   TEXT NOT NULL DEFAULT 'seed' CHECK (origin_kind IN ('seed', 'research')),
    ADD COLUMN source_url    TEXT,
    ADD COLUMN researched_at TIMESTAMPTZ;

-- Trạng thái tra cứu mỗi điểm đến (khóa = tên viết thường): chặn tra trùng, cho giao diện hỏi tiến độ.
CREATE TABLE destination_research (
    destination_key TEXT PRIMARY KEY,
    destination     TEXT NOT NULL,
    origin          TEXT NOT NULL,
    status          TEXT NOT NULL CHECK (status IN ('running', 'done', 'failed')),
    started_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    finished_at     TIMESTAMPTZ,
    error           TEXT,
    -- Số dòng đã lưu / bị loại khi kiểm tra, để hiện cho người dùng và debug.
    summary         JSONB
);
