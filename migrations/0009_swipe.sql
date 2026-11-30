-- Quẹt chung từ quỹ (BL §7.6, D10) và ngân sách sống (quyết định 30/11).

-- Điểm bán giả lập: tên hư cấu, mảng dữ liệu sửa sau. category khớp plan_items.category.
CREATE TABLE merchants (
    id          UUID PRIMARY KEY,
    destination TEXT NOT NULL,
    name        TEXT NOT NULL,
    category    TEXT NOT NULL CHECK (category IN ('food', 'activity'))
);
INSERT INTO merchants (id, destination, name, category) VALUES
    ('00000000-0000-4000-8000-0000000d5401', 'Đà Lạt', 'Quán lẩu Đồi Thông', 'food'),
    ('00000000-0000-4000-8000-0000000d5402', 'Đà Lạt', 'Cà phê Sương Mù',    'food'),
    ('00000000-0000-4000-8000-0000000d5403', 'Đà Lạt', 'Vườn hoa Mây Hồng',  'activity');

-- Mã quẹt riêng mỗi thành viên (QR trên điện thoại), tạo khi chủ quỹ bật quẹt chung.
ALTER TABLE fund_members ADD COLUMN swipe_code TEXT UNIQUE;

-- swipe: khoản quẹt từ quỹ; approve_until_sim: vượt hạn mức ngày, chờ một thành viên khác duyệt đến lúc này.
ALTER TABLE expenses ADD COLUMN swipe BOOLEAN NOT NULL DEFAULT false;
ALTER TABLE expenses ADD COLUMN swipe_key TEXT UNIQUE;
ALTER TABLE expenses ADD COLUMN approve_until_sim TIMESTAMPTZ;

-- Lúc chuyển sang pha đang đi: tính số ngày còn lại cho ngân sách sống.
ALTER TABLE trips ADD COLUMN traveling_at_sim TIMESTAMPTZ;
