-- Điểm tham quan Đà Lạt có giá vé và thời gian (quyết định 01/12): lịch trình đề xuất điểm cụ thể, giờ, giá vé,
-- và dự toán cộng vé từng điểm thay cho dòng chung "Vé tham quan, vui chơi".
--
-- Giá: giá vé người lớn tham khảo, tra ngày 01/12/2026 từ các trang du lịch (không phải bảng giá chính thức của
-- đơn vị quản lý; các nguồn lệch nhau, ghi trong cột `source`). Giao diện ghi "giá tham khảo".
-- duration_min: thời gian gợi ý ở mỗi điểm, ước tính của team (nguồn không ghi), để xếp lịch.
-- Đơn vị giá như kind = ticket: giá mỗi người cho cả chuyến.

ALTER TABLE service_catalog
    ADD COLUMN duration_min INT CHECK (duration_min > 0),
    ADD COLUMN area         TEXT,
    ADD COLUMN source       TEXT,
    ADD COLUMN retired      BOOLEAN NOT NULL DEFAULT false;

-- Nơi công cộng không bán vé có giá 0; dòng dự toán giá 0 thì không tạo.
ALTER TABLE service_catalog DROP CONSTRAINT service_catalog_price_check,
    ADD CONSTRAINT service_catalog_price_check CHECK (price >= 0);

-- Dòng chung cũ: không đưa cho Planner nữa (giữ lại vì kế hoạch cũ còn tham chiếu).
UPDATE service_catalog SET retired = true WHERE id = '00000000-0000-4000-8000-00000000da03';

INSERT INTO service_catalog (id, kind, destination, name, price, duration_min, area, source) VALUES
    ('00000000-0000-4000-8000-00000000da10', 'ticket', 'Đà Lạt', 'Vườn hoa thành phố', 40000, 60, 'Trung tâm',
     'vinwonders.com (giá có thể đổi); vinpearl.com ghi 30.000'),
    ('00000000-0000-4000-8000-00000000da11', 'ticket', 'Đà Lạt', 'Ga Đà Lạt', 50000, 45, 'Trung tâm',
     'mia.vn, cập nhật 2026; vinwonders.com ghi 5.000 (có lẽ giá cũ)'),
    ('00000000-0000-4000-8000-00000000da12', 'ticket', 'Đà Lạt', 'Dinh Bảo Đại (Dinh III)', 25000, 60, 'Trung tâm',
     'mia.vn, cập nhật 12/2024; finhay.com.vn ghi khoảng 40.000'),
    ('00000000-0000-4000-8000-00000000da13', 'ticket', 'Đà Lạt', 'Thung lũng Tình Yêu', 250000, 120, 'Phía bắc',
     'mytour.vn; vietnamairlines.com ghi khoảng 100.000–510.000 tùy gói (2025)'),
    ('00000000-0000-4000-8000-00000000da14', 'ticket', 'Đà Lạt', 'Cáp treo Đồi Robin – Thiền viện Trúc Lâm (khứ hồi)',
     100000, 90, 'Hồ Tuyền Lâm', 'vinpearl.com, vinwonders.com; mia.vn ghi 160.000; Thiền viện vào cửa miễn phí'),
    ('00000000-0000-4000-8000-00000000da15', 'ticket', 'Đà Lạt', 'Thác Datanla (vé tham quan)', 50000, 90, 'Đèo Prenn',
     'vietjetair.com; máng trượt tính riêng khoảng 80.000–100.000'),
    ('00000000-0000-4000-8000-00000000da16', 'ticket', 'Đà Lạt', 'Khu du lịch Langbiang (vé cổng)', 50000, 150,
     'Lạc Dương', 'vietnamtourism.com, vinpearl.com; xe jeep lên đỉnh tính riêng khoảng 120.000/người'),
    ('00000000-0000-4000-8000-00000000da17', 'ticket', 'Đà Lạt', 'Đường hầm điêu khắc', 90000, 60, 'Hồ Tuyền Lâm',
     'vinwonders.com (một nguồn, chưa đối chiếu)'),
    ('00000000-0000-4000-8000-00000000da18', 'ticket', 'Đà Lạt', 'Quảng trường Lâm Viên', 0, 45, 'Trung tâm',
     'nơi công cộng, không bán vé');
