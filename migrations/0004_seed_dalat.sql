-- Danh mục và giá giả lập cho Đà Lạt, lấy từ bảng ví dụ BL §7.4 (quyết định 29/11).
-- 5 người, 3 ngày 2 đêm: 2.500.000 + 3.000.000 + 4.500.000 + 2.500.000 = 12.500.000; + 10% = 13.750.000.
--
-- Đơn vị giá (code tính số lượng, LLM không ghi giá):
--   service_catalog.kind = stay        → giá mỗi đêm cho cả nhóm (số đêm = số ngày − 1)
--   service_catalog.kind = bus|flight|ticket → giá mỗi người cho cả chuyến
--   price_estimates                    → giá mỗi người mỗi ngày
-- Mảng dữ liệu bổ sung điểm đến và hạng mục bằng migration sau.

-- refundable để mặc định (false): BL chưa nói hạng mục nào hoàn được.
INSERT INTO service_catalog (id, kind, destination, name, price) VALUES
    ('00000000-0000-4000-8000-00000000da01', 'bus',    'Đà Lạt', 'Vé xe giường nằm khứ hồi', 500000),
    ('00000000-0000-4000-8000-00000000da02', 'stay',   'Đà Lạt', 'Homestay cho cả nhóm',     1500000),
    ('00000000-0000-4000-8000-00000000da03', 'ticket', 'Đà Lạt', 'Vé tham quan, vui chơi',   500000);

INSERT INTO price_estimates (destination, category, per_person_per_day) VALUES
    ('Đà Lạt', 'food', 300000);
