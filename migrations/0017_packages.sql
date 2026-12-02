-- 3 gói khi đổi budget (quyết định 02/12): Tiết kiệm / Cân bằng / Xịn khác nhau ở chỗ ở, ăn uống và điểm vui chơi.
-- Nhóm bầu chọn 1 gói (một vòng, gói thắng là kế hoạch; hòa thì chủ quỹ quyết), cùng lúc với phiếu dự phòng.

ALTER TABLE votes DROP CONSTRAINT votes_subject_check,
    ADD CONSTRAINT votes_subject_check CHECK (subject IN ('plan', 'destination', 'expense', 'purchase', 'shortfall',
        'pact_change', 'transparent_off', 'replacement', 'rebalance', 'buffer', 'package'));

-- Giá theo hạng, mỗi người mỗi ngày (chỗ ở: giá phòng đôi ở giữa khoảng nguồn ghi ÷ 2, tính theo đêm).
-- tier 1 = tiết kiệm (homestay, ăn bình dân), 2 = cân bằng (khách sạn 3 sao, tầm trung), 3 = xịn (4–5 sao, nhà hàng).
CREATE TABLE price_tiers (
    destination        TEXT NOT NULL,
    category           TEXT NOT NULL CHECK (category IN ('stay', 'food')),
    tier               SMALLINT NOT NULL CHECK (tier BETWEEN 1 AND 3),
    per_person_per_day BIGINT NOT NULL CHECK (per_person_per_day > 0),
    source             TEXT NOT NULL,
    source_url         TEXT NOT NULL,
    PRIMARY KEY (destination, category, tier)
);

INSERT INTO price_tiers (destination, category, tier, per_person_per_day, source, source_url) VALUES
-- Ăn uống: bảng theo thành phố, mỗi người mỗi ngày (vietnamtourism.com, 03/10/2026). Thành phố không có trong bảng
-- (Đà Lạt, Nha Trang, Vũng Tàu) dùng dòng chung "Tiết kiệm 200.000 / Tầm trung 450.000 / Cao cấp 1.200.000".
('Hà Nội',    'food', 1, 200000,  'Hà Nội 150.000–220.000 / 350.000–550.000 / 900.000–2.000.000', 'https://www.vietnamtourism.com/vi/nen-du-tru-bao-nhieu-cho-an-uong-moi-ngay-o-viet-nam'),
('Hà Nội',    'food', 2, 450000,  'như trên', 'https://www.vietnamtourism.com/vi/nen-du-tru-bao-nhieu-cho-an-uong-moi-ngay-o-viet-nam'),
('Hà Nội',    'food', 3, 1200000, 'như trên', 'https://www.vietnamtourism.com/vi/nen-du-tru-bao-nhieu-cho-an-uong-moi-ngay-o-viet-nam'),
('Đà Nẵng',   'food', 1, 200000,  'Đà Nẵng 150.000–220.000 / 350.000–550.000 / 800.000–1.800.000', 'https://www.vietnamtourism.com/vi/nen-du-tru-bao-nhieu-cho-an-uong-moi-ngay-o-viet-nam'),
('Đà Nẵng',   'food', 2, 450000,  'như trên', 'https://www.vietnamtourism.com/vi/nen-du-tru-bao-nhieu-cho-an-uong-moi-ngay-o-viet-nam'),
('Đà Nẵng',   'food', 3, 1200000, 'như trên', 'https://www.vietnamtourism.com/vi/nen-du-tru-bao-nhieu-cho-an-uong-moi-ngay-o-viet-nam'),
('Phú Quốc',  'food', 1, 250000,  'Phú Quốc 200.000–300.000 / 500.000–800.000 / 1.200.000–3.000.000', 'https://www.vietnamtourism.com/vi/nen-du-tru-bao-nhieu-cho-an-uong-moi-ngay-o-viet-nam'),
('Phú Quốc',  'food', 2, 650000,  'như trên', 'https://www.vietnamtourism.com/vi/nen-du-tru-bao-nhieu-cho-an-uong-moi-ngay-o-viet-nam'),
('Phú Quốc',  'food', 3, 1500000, 'như trên', 'https://www.vietnamtourism.com/vi/nen-du-tru-bao-nhieu-cho-an-uong-moi-ngay-o-viet-nam'),
('Sa Pa',     'food', 1, 200000,  'Sapa 150.000–220.000 / 350.000–500.000 / 800.000–1.500.000', 'https://www.vietnamtourism.com/vi/nen-du-tru-bao-nhieu-cho-an-uong-moi-ngay-o-viet-nam'),
('Sa Pa',     'food', 2, 420000,  'như trên', 'https://www.vietnamtourism.com/vi/nen-du-tru-bao-nhieu-cho-an-uong-moi-ngay-o-viet-nam'),
('Sa Pa',     'food', 3, 1100000, 'như trên', 'https://www.vietnamtourism.com/vi/nen-du-tru-bao-nhieu-cho-an-uong-moi-ngay-o-viet-nam'),
('Đà Lạt',    'food', 1, 200000,  'Dòng chung cả nước 200.000 / 450.000 / 1.200.000 (Đà Lạt không có trong bảng)', 'https://www.vietnamtourism.com/vi/nen-du-tru-bao-nhieu-cho-an-uong-moi-ngay-o-viet-nam'),
('Đà Lạt',    'food', 2, 450000,  'như trên', 'https://www.vietnamtourism.com/vi/nen-du-tru-bao-nhieu-cho-an-uong-moi-ngay-o-viet-nam'),
('Đà Lạt',    'food', 3, 1200000, 'như trên', 'https://www.vietnamtourism.com/vi/nen-du-tru-bao-nhieu-cho-an-uong-moi-ngay-o-viet-nam'),
('Nha Trang', 'food', 1, 200000,  'Dòng chung cả nước 200.000 / 450.000 / 1.200.000 (Nha Trang không có trong bảng)', 'https://www.vietnamtourism.com/vi/nen-du-tru-bao-nhieu-cho-an-uong-moi-ngay-o-viet-nam'),
('Nha Trang', 'food', 2, 450000,  'như trên', 'https://www.vietnamtourism.com/vi/nen-du-tru-bao-nhieu-cho-an-uong-moi-ngay-o-viet-nam'),
('Nha Trang', 'food', 3, 1200000, 'như trên', 'https://www.vietnamtourism.com/vi/nen-du-tru-bao-nhieu-cho-an-uong-moi-ngay-o-viet-nam'),
('Vũng Tàu',  'food', 1, 200000,  'Vũng Tàu tiết kiệm 150.000–250.000/ngày (18/09/2026); tầm trung, cao cấp: dòng chung cả nước', 'https://www.vietnamtourism.com/vi/vung-tau-bai-bien-ma-dan-sai-gon-thuc-su-i'),
('Vũng Tàu',  'food', 2, 450000,  'Dòng chung cả nước 450.000', 'https://www.vietnamtourism.com/vi/nen-du-tru-bao-nhieu-cho-an-uong-moi-ngay-o-viet-nam'),
('Vũng Tàu',  'food', 3, 1200000, 'Dòng chung cả nước 1.200.000', 'https://www.vietnamtourism.com/vi/nen-du-tru-bao-nhieu-cho-an-uong-moi-ngay-o-viet-nam'),
-- Chỗ ở
('Đà Lạt',    'stay', 1, 175000,  'Phòng đôi bình dân 250.000–450.000 (01/10/2026)', 'https://www.vietnamtourism.com/vi/noi-o-tai-a-lat-cac-khu-vuc-va-lua-chon-khach-san-theo-ngan-'),
('Đà Lạt',    'stay', 2, 475000,  'Khách sạn tầm trung 700.000–1.200.000/đêm', 'https://www.vietnamtourism.com/vi/noi-o-tai-a-lat-cac-khu-vuc-va-lua-chon-khach-san-theo-ngan-'),
('Đà Lạt',    'stay', 3, 1500000, 'Cao cấp giá bắt đầu 2.500.000–4.000.000/đêm', 'https://www.vietnamtourism.com/vi/noi-o-tai-a-lat-cac-khu-vuc-va-lua-chon-khach-san-theo-ngan-'),
('Đà Nẵng',   'stay', 1, 240000,  'Phòng riêng tiết kiệm 350.000–600.000 (29/08/2026)', 'https://www.vietnamtourism.com/vi/nen-o-au-tai-a-nang-cac-khu-vuc-va-lua-chon-khach-san-theo-n'),
('Đà Nẵng',   'stay', 2, 750000,  'Khách sạn tầm trung 1–2,5 triệu/đêm', 'https://www.vietnamtourism.com/vi/nen-o-au-tai-a-nang-cac-khu-vuc-va-lua-chon-khach-san-theo-n'),
('Đà Nẵng',   'stay', 3, 1500000, 'Khu nghỉ dưỡng cao cấp từ 3 triệu/đêm', 'https://www.vietnamtourism.com/vi/nen-o-au-tai-a-nang-cac-khu-vuc-va-lua-chon-khach-san-theo-n'),
('Nha Trang', 'stay', 1, 175000,  'Phòng riêng 250.000–450.000 (21/10/2026)', 'https://www.vietnamtourism.com/vi/nha-trang-tiet-kiem-chi-phi-thuc-te-moi-ngay-nam-2026'),
('Nha Trang', 'stay', 2, 450000,  '3 sao 600.000–1.200.000 (momo.vn)', 'https://www.momo.vn/blog/dia-diem-du-lich-nha-trang-c101dt870'),
('Nha Trang', 'stay', 3, 1250000, '4 sao 1.200.000–2.500.000, 5 sao từ 2.500.000 (momo.vn)', 'https://www.momo.vn/blog/dia-diem-du-lich-nha-trang-c101dt870'),
('Phú Quốc',  'stay', 1, 175000,  'Homestay 200.000–500.000 (momo.vn)', 'https://momo.vn/blog/kinh-nghiem-du-lich-phu-quoc-tu-tuc-a-den-z-c101dt203'),
('Phú Quốc',  'stay', 2, 400000,  '3 sao 600.000–1.000.000 (momo.vn)', 'https://momo.vn/blog/kinh-nghiem-du-lich-phu-quoc-tu-tuc-a-den-z-c101dt203'),
('Phú Quốc',  'stay', 3, 1400000, 'Resort 4–5 sao 1.600.000–4.000.000 (momo.vn)', 'https://momo.vn/blog/kinh-nghiem-du-lich-phu-quoc-tu-tuc-a-den-z-c101dt203'),
('Hà Nội',    'stay', 1, 275000,  'Phố Cổ phòng riêng tiết kiệm 400.000–700.000 (03/10/2026)', 'https://www.vietnamtourism.com/vi/nen-o-au-tai-ha-noi-nhung-khu-pho-tot-nhat-cho-moi-ngan-sach'),
('Hà Nội',    'stay', 2, 675000,  'Phố Cổ tầm trung 900.000–1.800.000', 'https://www.vietnamtourism.com/vi/nen-o-au-tai-ha-noi-nhung-khu-pho-tot-nhat-cho-moi-ngan-sach'),
('Hà Nội',    'stay', 3, 1750000, 'Khu Pháp 4 sao 2.500.000–4.500.000', 'https://www.vietnamtourism.com/vi/nen-o-au-tai-ha-noi-nhung-khu-pho-tot-nhat-cho-moi-ngan-sach'),
('Sa Pa',     'stay', 1, 275000,  'Homestay 150.000–400.000/người/đêm (20/09/2026)', 'https://sunparadiseland.com/SunParadiseLandSaPa/tin-tuc/di-sa-pa-2-ngay-1-dem-gia-bao-nhieu-goi-y-muc-ngan-sach-cu-the-29204'),
('Sa Pa',     'stay', 2, 650000,  '3 sao trung tâm 600.000–2.000.000/phòng đôi', 'https://sunparadiseland.com/SunParadiseLandSaPa/tin-tuc/di-sa-pa-2-ngay-1-dem-gia-bao-nhieu-goi-y-muc-ngan-sach-cu-the-29204'),
('Sa Pa',     'stay', 3, 1000000, '4 sao, resort từ 2.000.000/đêm', 'https://sunparadiseland.com/SunParadiseLandSaPa/tin-tuc/di-sa-pa-2-ngay-1-dem-gia-bao-nhieu-goi-y-muc-ngan-sach-cu-the-29204'),
('Vũng Tàu',  'stay', 1, 175000,  'Nhà nghỉ, hostel 250.000–450.000 (17/04/2026)', 'https://mia.vn/cam-nang-du-lich/du-lich-vung-tau-12052'),
('Vũng Tàu',  'stay', 2, 575000,  'Khách sạn 3–4 sao 800.000–1.500.000', 'https://mia.vn/cam-nang-du-lich/du-lich-vung-tau-12052'),
('Vũng Tàu',  'stay', 3, 1250000, 'Imperial, Pullman từ 2.500.000/đêm', 'https://mia.vn/cam-nang-du-lich/du-lich-vung-tau-12052');

-- Điểm cả ngày (ước tính của team) quá sức chứa một ngày tham quan (360 phút) thì không bao giờ xếp được: hạ về 360.
UPDATE service_catalog SET duration_min = 360 WHERE duration_min > 360 AND kind = 'ticket';
