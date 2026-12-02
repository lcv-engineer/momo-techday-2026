-- Thêm điểm đến gần TP.HCM để agent gợi ý khi câu lên kèo chưa có điểm đến (BL §7.4; quyết định 01/12).
-- GIÁ GIẢ LẬP, chưa đối chiếu nguồn thật nào: chỉ để demo. Cùng đơn vị giá với 0004_seed_dalat.sql:
--   stay → mỗi đêm cho cả nhóm; bus|flight|ticket → mỗi người cả chuyến; price_estimates → mỗi người mỗi ngày.

INSERT INTO service_catalog (id, kind, destination, name, price) VALUES
    ('00000000-0000-4000-8000-0000000b0101', 'bus',    'Vũng Tàu',   'Vé xe khứ hồi',            300000),
    ('00000000-0000-4000-8000-0000000b0102', 'stay',   'Vũng Tàu',   'Homestay cho cả nhóm',     1200000),
    ('00000000-0000-4000-8000-0000000b0103', 'ticket', 'Vũng Tàu',   'Vé tham quan, vui chơi',   300000),
    ('00000000-0000-4000-8000-0000000b0201', 'bus',    'Phan Thiết', 'Vé xe khứ hồi',            400000),
    ('00000000-0000-4000-8000-0000000b0202', 'stay',   'Phan Thiết', 'Resort nhỏ cho cả nhóm',   1500000),
    ('00000000-0000-4000-8000-0000000b0203', 'ticket', 'Phan Thiết', 'Vé tham quan, vui chơi',   350000),
    ('00000000-0000-4000-8000-0000000b0301', 'bus',    'Cần Thơ',    'Vé xe khứ hồi',            350000),
    ('00000000-0000-4000-8000-0000000b0302', 'stay',   'Cần Thơ',    'Homestay cho cả nhóm',     1000000),
    ('00000000-0000-4000-8000-0000000b0303', 'ticket', 'Cần Thơ',    'Tour chợ nổi',             250000),
    ('00000000-0000-4000-8000-0000000b0401', 'bus',    'Nha Trang',  'Vé xe giường nằm khứ hồi', 700000),
    ('00000000-0000-4000-8000-0000000b0402', 'stay',   'Nha Trang',  'Khách sạn cho cả nhóm',    1800000),
    ('00000000-0000-4000-8000-0000000b0403', 'ticket', 'Nha Trang',  'Vé tham quan, vui chơi',   800000);

INSERT INTO price_estimates (destination, category, per_person_per_day) VALUES
    ('Vũng Tàu',   'food', 250000),
    ('Phan Thiết', 'food', 300000),
    ('Cần Thơ',    'food', 250000),
    ('Nha Trang',  'food', 350000);
