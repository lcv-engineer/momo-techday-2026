-- Kho dữ liệu 6 điểm đến phổ biến (quyết định 02/12): Đà Nẵng (kèm Hội An), Nha Trang, Phú Quốc, Hà Nội, Sa Pa,
-- Vũng Tàu; bổ sung vé máy bay cho Đà Lạt. Tra web ngày 02/12/2026, đọc giá trên trang nguồn (`source_url`),
-- ghi ngày trang và chỗ các nguồn lệch nhau trong `source`. Giá tham khảo, không phải bảng giá chính thức.
--
-- Đơn vị (như 0004): ticket / bus / flight = mỗi người cho cả chuyến (xe, máy bay = khứ hồi = 2 × một chiều);
-- price_estimates = mỗi người mỗi ngày (stay: giá phòng đôi ÷ 2).
-- duration_min (điểm tham quan) và travel_min ghi "ước tính" khi trang nguồn không nói: ước tính của team.
-- Giá máy bay: hạng phổ thông, mùa thường, lấy giữa khoảng giá nguồn ghi.
-- Nơi xuất phát của xe và máy bay: TP.HCM (mặc định của form lên kèo).

-- Thời gian đi một chiều (phút) để agent gợi ý xe hay bay: xe ≤ 10 giờ thì đi xe, xa hơn thì bay.
ALTER TABLE service_catalog ADD COLUMN travel_min INT CHECK (travel_min > 0);

-- Đà Lạt: xe giường nằm 6–8 giờ (vietnamtourism.com, cập nhật 01/12/2026).
UPDATE service_catalog SET travel_min = 420, from_place = 'TP.HCM'
 WHERE id = '00000000-0000-4000-8000-00000000da01';

-- Nha Trang, Vũng Tàu: 0013_seed_destinations (nhánh main) có dòng chung giá giả lập chưa đối chiếu nguồn; bản có nguồn
-- bên dưới thay thế (cho nghỉ, không xóa vì kế hoạch cũ còn tham chiếu). Phan Thiết, Cần Thơ giữ nguyên.
UPDATE service_catalog SET retired = true
 WHERE id IN ('00000000-0000-4000-8000-0000000b0101', '00000000-0000-4000-8000-0000000b0102',
              '00000000-0000-4000-8000-0000000b0103', '00000000-0000-4000-8000-0000000b0401',
              '00000000-0000-4000-8000-0000000b0402', '00000000-0000-4000-8000-0000000b0403');

-- Đà Nẵng: dữ liệu agent tra ngày 01/12 được thay bằng bản có nguồn bên dưới (giữ dòng, kế hoạch cũ còn tham chiếu).
UPDATE service_catalog SET retired = true WHERE destination = 'Đà Nẵng' AND origin_kind = 'research';

INSERT INTO service_catalog
    (id, kind, destination, name, price, duration_min, area, travel_min, from_place, source, source_url) VALUES
-- ===== Đà Lạt: máy bay =====
('00000000-0000-4000-8000-00000000da30', 'flight', 'Đà Lạt', 'Vé máy bay TP.HCM – Đà Lạt (khứ hồi)', 2000000, NULL, NULL, 50, 'TP.HCM',
 'Một chiều: Vietnam Airlines 1.000.000–2.200.000, Vietjet 700.000–1.500.000; bay 50 phút (cập nhật 01/10/2026)',
 'https://www.vietnamtourism.com/vi/di-chuyen-en-a-lat-may-bay-xe-khach-va-cac-tuyen-xe-giuong-n'),

-- ===== Đà Nẵng =====
('00000000-0000-4000-8000-00000000d001', 'bus', 'Đà Nẵng', 'Vé xe giường nằm TP.HCM – Đà Nẵng (khứ hồi)', 820000, NULL, NULL, 1080, 'TP.HCM',
 'Phương Trang giường nằm "từ 410.000Đ/ người" một chiều (trang không ghi ngày); thời gian 18 giờ là ước tính',
 'https://www.momo.vn/blog/dat-ve-xe-di-da-nang-c101dt1686'),
('00000000-0000-4000-8000-00000000d002', 'flight', 'Đà Nẵng', 'Vé máy bay TP.HCM – Đà Nẵng (khứ hồi)', 2200000, NULL, NULL, 75, 'TP.HCM',
 'Một chiều đã gồm thuế 800.000–1.400.000, bay 1 giờ 15 phút (cập nhật 21/10/2026)',
 'https://www.vietnamtourism.com/vi/gia-ve-may-bay-noi-ia-vietnam-airlines-2026-bang-gia-cach-sa'),
('00000000-0000-4000-8000-00000000d010', 'ticket', 'Đà Nẵng', 'Bà Nà Hills (cáp treo khứ hồi)', 1000000, 420, 'Hòa Vang', NULL, NULL,
 'Người lớn không thường trú 1.000.000 (danangfantasticity 22/01/2026; luhanhvietnam 07/08/2026 cùng giá)',
 'https://danangfantasticity.com/discovery/plan-your-da-nang-journey-2026-updated-admission-prices-for-attractions-and-tourist-sites'),
('00000000-0000-4000-8000-00000000d011', 'ticket', 'Đà Nẵng', 'Ngũ Hành Sơn (đỉnh Thủy Sơn)', 40000, 120, 'Ngũ Hành Sơn', NULL, NULL,
 '40.000 (hai nguồn); thang máy 15.000/lượt, động Âm Phủ 20.000 tính riêng',
 'https://danangfantasticity.com/discovery/plan-your-da-nang-journey-2026-updated-admission-prices-for-attractions-and-tourist-sites'),
('00000000-0000-4000-8000-00000000d012', 'ticket', 'Đà Nẵng', 'Chùa Linh Ứng Bãi Bụt', 0, 60, 'Sơn Trà', NULL, NULL,
 'Miễn phí (mục "địa điểm miễn phí", 07/08/2026)',
 'https://luhanhvietnam.com.vn/du-lich/gia-ve-tham-quan-cac-dia-diem-du-lich-da-nang-2026-day-du-moi-nhat.html'),
('00000000-0000-4000-8000-00000000d013', 'ticket', 'Đà Nẵng', 'Bán đảo Sơn Trà', 0, 120, 'Sơn Trà', NULL, NULL,
 '"Không thu phí cổng tham quan"; khu hải đăng Tiên Sa khoảng 20.000',
 'https://luhanhvietnam.com.vn/du-lich/gia-ve-tham-quan-cac-dia-diem-du-lich-da-nang-2026-day-du-moi-nhat.html'),
('00000000-0000-4000-8000-00000000d014', 'ticket', 'Đà Nẵng', 'Asia Park – Sun World Đà Nẵng Wonders', 250000, 180, 'Hải Châu', NULL, NULL,
 'Vé all-in-one 250.000 (07/08/2026)',
 'https://luhanhvietnam.com.vn/du-lich/gia-ve-tham-quan-cac-dia-diem-du-lich-da-nang-2026-day-du-moi-nhat.html'),
('00000000-0000-4000-8000-00000000d015', 'ticket', 'Đà Nẵng', 'Công viên suối khoáng nóng Núi Thần Tài', 490000, 240, 'Hòa Vang', NULL, NULL,
 '490.000 (hai nguồn)',
 'https://danangfantasticity.com/discovery/plan-your-da-nang-journey-2026-updated-admission-prices-for-attractions-and-tourist-sites'),
('00000000-0000-4000-8000-00000000d016', 'ticket', 'Đà Nẵng', 'Bảo tàng Điêu khắc Chăm', 60000, 60, 'Hải Châu', NULL, NULL,
 '60.000 (danangfantasticity); luhanhvietnam ghi 40.000',
 'https://danangfantasticity.com/discovery/plan-your-da-nang-journey-2026-updated-admission-prices-for-attractions-and-tourist-sites'),
('00000000-0000-4000-8000-00000000d017', 'ticket', 'Đà Nẵng', 'Phố cổ Hội An', 80000, 180, 'Hội An', NULL, NULL,
 'Khách Việt 80.000, khách quốc tế 120.000',
 'https://danangfantasticity.com/discovery/plan-your-da-nang-journey-2026-updated-admission-prices-for-attractions-and-tourist-sites'),
('00000000-0000-4000-8000-00000000d018', 'ticket', 'Đà Nẵng', 'Cầu Rồng (phun lửa 21:00 thứ 7, CN)', 0, 45, 'Hải Châu', NULL, NULL,
 'Miễn phí (07/08/2026)',
 'https://luhanhvietnam.com.vn/du-lich/gia-ve-tham-quan-cac-dia-diem-du-lich-da-nang-2026-day-du-moi-nhat.html'),
('00000000-0000-4000-8000-00000000d019', 'ticket', 'Đà Nẵng', 'Bảo tàng Đà Nẵng', 50000, 60, 'Hải Châu', NULL, NULL,
 '50.000 (danangfantasticity); luhanhvietnam ghi 20.000',
 'https://danangfantasticity.com/discovery/plan-your-da-nang-journey-2026-updated-admission-prices-for-attractions-and-tourist-sites'),
('00000000-0000-4000-8000-00000000d01a', 'ticket', 'Đà Nẵng', 'Khu du lịch Hòa Phú Thành', 150000, 180, 'Hòa Vang', NULL, NULL,
 'Người lớn 150.000',
 'https://danangfantasticity.com/discovery/plan-your-da-nang-journey-2026-updated-admission-prices-for-attractions-and-tourist-sites'),

-- ===== Nha Trang =====
('00000000-0000-4000-8000-00000000a001', 'bus', 'Nha Trang', 'Vé xe giường nằm TP.HCM – Nha Trang (khứ hồi)', 640000, NULL, NULL, 480, 'TP.HCM',
 'Giường nằm 320.000 một chiều, 6 giờ 30 – 9 giờ (giá xe cập nhật 24/10/2026)',
 'https://www.vietnamtourism.com/vi/transport/ho-chi-minh-city-nha-trang'),
('00000000-0000-4000-8000-00000000a002', 'flight', 'Nha Trang', 'Vé máy bay TP.HCM – Nha Trang (khứ hồi)', 1500000, NULL, NULL, 60, 'TP.HCM',
 '"1.000.000 – 1.500.000 VNĐ/khứ hồi/người" (17/12/2025); bay khoảng 1 giờ (vietnamtourism)',
 'https://vinwonders.com/vi/wonderpedia/news/tong-hop-chi-phi-du-lich-nha-trang-tu-tuc-va-theo-tour-chi-tiet/'),
('00000000-0000-4000-8000-00000000a010', 'ticket', 'Nha Trang', 'VinWonders Nha Trang (gồm cáp treo)', 880000, 480, 'Hòn Tre', NULL, NULL,
 '880.000 vé một ngày (21/10/2026); vinwonders.com ghi 1.050.000 (01/01/2026)',
 'https://www.vietnamtourism.com/vi/nha-trang-tiet-kiem-chi-phi-thuc-te-moi-ngay-nam-2026'),
('00000000-0000-4000-8000-00000000a011', 'ticket', 'Nha Trang', 'Tháp Bà Ponagar', 30000, 60, 'Vĩnh Phước', NULL, NULL,
 '30.000 (vietnamtourism 21/10/2026, momo.vn)',
 'https://www.vietnamtourism.com/vi/nha-trang-tiet-kiem-chi-phi-thuc-te-moi-ngay-nam-2026'),
('00000000-0000-4000-8000-00000000a012', 'ticket', 'Nha Trang', 'Hòn Chồng', 25000, 45, 'Vĩnh Phước', NULL, NULL,
 '25.000 (một nguồn, trang không ghi ngày)',
 'https://www.momo.vn/blog/dia-diem-du-lich-nha-trang-c101dt870'),
('00000000-0000-4000-8000-00000000a013', 'ticket', 'Nha Trang', 'Viện Hải dương học', 40000, 60, 'Vĩnh Nguyên', NULL, NULL,
 '40.000 (một nguồn, trang không ghi ngày)',
 'https://www.momo.vn/blog/dia-diem-du-lich-nha-trang-c101dt870'),
('00000000-0000-4000-8000-00000000a014', 'ticket', 'Nha Trang', 'Tắm bùn khoáng Tháp Bà', 150000, 120, 'Vĩnh Phước', NULL, NULL,
 '150.000 một buổi (21/10/2026); momo.vn ghi 200.000–300.000',
 'https://www.vietnamtourism.com/vi/nha-trang-tiet-kiem-chi-phi-thuc-te-moi-ngay-nam-2026'),
('00000000-0000-4000-8000-00000000a015', 'ticket', 'Nha Trang', 'Chùa Long Sơn', 0, 45, 'Trung tâm', NULL, NULL,
 'Miễn phí (21/10/2026)',
 'https://www.vietnamtourism.com/vi/nha-trang-tiet-kiem-chi-phi-thuc-te-moi-ngay-nam-2026'),
('00000000-0000-4000-8000-00000000a016', 'ticket', 'Nha Trang', 'Nhà thờ Núi', 0, 30, 'Trung tâm', NULL, NULL,
 'Miễn phí',
 'https://www.momo.vn/blog/dia-diem-du-lich-nha-trang-c101dt870'),
('00000000-0000-4000-8000-00000000a017', 'ticket', 'Nha Trang', 'Tour 4 đảo (Hòn Mun, Hòn Tằm, Hòn Một, làng chài)', 350000, 420, 'Vịnh Nha Trang', NULL, NULL,
 'momo.vn 250.000–350.000; vietnamtourism 300.000–500.000 kèm bữa trưa',
 'https://www.momo.vn/blog/dia-diem-du-lich-nha-trang-c101dt870'),

-- ===== Phú Quốc (ra đảo: chỉ máy bay) =====
('00000000-0000-4000-8000-00000000b002', 'flight', 'Phú Quốc', 'Vé máy bay TP.HCM – Phú Quốc (khứ hồi)', 2400000, NULL, NULL, 60, 'TP.HCM',
 'Một chiều 600.000–1.200.000, cao điểm 1.500.000–2.500.000 (21/10/2026); thời gian bay là ước tính',
 'https://www.vietnamtourism.com/vi/gia-ve-may-bay-noi-ia-vietnam-airlines-2026-bang-gia-cach-sa'),
('00000000-0000-4000-8000-00000000b010', 'ticket', 'Phú Quốc', 'Cáp treo Hòn Thơm (gồm Aquatopia, Exotica)', 850000, 360, 'An Thới', NULL, NULL,
 'Người lớn 850.000 (cập nhật 04/05/2026); momo.vn ghi 600.000',
 'https://sunparadiseland.com/SunParadiseLandPhuQuoc/tin-tuc/cap-nhat-gia-ve-sun-world-hon-thom-moi-va-day-du-nhat-2026-18758'),
('00000000-0000-4000-8000-00000000b011', 'ticket', 'Phú Quốc', 'VinWonders Phú Quốc', 600000, 360, 'Gành Dầu', NULL, NULL,
 '600.000 mua lẻ (một nguồn; trang giá chính thức không đọc được)',
 'https://momo.vn/blog/kinh-nghiem-du-lich-phu-quoc-tu-tuc-a-den-z-c101dt203'),
('00000000-0000-4000-8000-00000000b012', 'ticket', 'Phú Quốc', 'Vinpearl Safari Phú Quốc', 550000, 240, 'Gành Dầu', NULL, NULL,
 '550.000 mua lẻ (một nguồn; trang giá chính thức không đọc được)',
 'https://momo.vn/blog/kinh-nghiem-du-lich-phu-quoc-tu-tuc-a-den-z-c101dt203'),
('00000000-0000-4000-8000-00000000b013', 'ticket', 'Phú Quốc', 'Grand World Phú Quốc', 0, 180, 'Gành Dầu', NULL, NULL,
 '"Miễn phí vào cổng"; show và bảo tàng tính riêng',
 'https://momo.vn/blog/kinh-nghiem-du-lich-phu-quoc-tu-tuc-a-den-z-c101dt203'),
('00000000-0000-4000-8000-00000000b014', 'ticket', 'Phú Quốc', 'Nhà tù Phú Quốc', 0, 60, 'An Thới', NULL, NULL,
 'Di tích lịch sử, miễn phí',
 'https://momo.vn/blog/kinh-nghiem-du-lich-phu-quoc-tu-tuc-a-den-z-c101dt203'),
('00000000-0000-4000-8000-00000000b015', 'ticket', 'Phú Quốc', 'Dinh Cậu', 0, 45, 'Dương Đông', NULL, NULL,
 'Miễn phí',
 'https://momo.vn/blog/kinh-nghiem-du-lich-phu-quoc-tu-tuc-a-den-z-c101dt203'),
('00000000-0000-4000-8000-00000000b016', 'ticket', 'Phú Quốc', 'Bãi Sao', 0, 180, 'An Thới', NULL, NULL,
 'Tắm biển miễn phí',
 'https://momo.vn/blog/kinh-nghiem-du-lich-phu-quoc-tu-tuc-a-den-z-c101dt203'),
('00000000-0000-4000-8000-00000000b017', 'ticket', 'Phú Quốc', 'Chợ đêm Phú Quốc', 0, 90, 'Dương Đông', NULL, NULL,
 'Miễn phí',
 'https://momo.vn/blog/kinh-nghiem-du-lich-phu-quoc-tu-tuc-a-den-z-c101dt203'),
('00000000-0000-4000-8000-00000000b018', 'ticket', 'Phú Quốc', 'Suối Tranh', 30000, 90, 'Dương Tơ', NULL, NULL,
 '30.000',
 'https://momo.vn/blog/kinh-nghiem-du-lich-phu-quoc-tu-tuc-a-den-z-c101dt203'),
('00000000-0000-4000-8000-00000000b019', 'ticket', 'Phú Quốc', 'Tour 4 đảo Nam (lặn ngắm san hô, bữa trưa)', 450000, 420, 'An Thới', NULL, NULL,
 '350.000–450.000',
 'https://momo.vn/blog/kinh-nghiem-du-lich-phu-quoc-tu-tuc-a-den-z-c101dt203'),

-- ===== Hà Nội (xa TP.HCM: chỉ máy bay) =====
('00000000-0000-4000-8000-00000000c002', 'flight', 'Hà Nội', 'Vé máy bay TP.HCM – Hà Nội (khứ hồi)', 2700000, NULL, NULL, 120, 'TP.HCM',
 'Phổ thông một chiều đã gồm thuế 1.000.000–1.700.000, bay 2 giờ (21/10/2026)',
 'https://www.vietnamtourism.com/vi/gia-ve-may-bay-noi-ia-vietnam-airlines-2026-bang-gia-cach-sa'),
('00000000-0000-4000-8000-00000000c010', 'ticket', 'Hà Nội', 'Lăng Chủ tịch Hồ Chí Minh', 0, 60, 'Ba Đình', NULL, NULL,
 'Miễn phí (trang đăng 11/12/2024)',
 'https://www.greensm.com/vn-vi/news/ve-vao-lang-bac'),
('00000000-0000-4000-8000-00000000c011', 'ticket', 'Hà Nội', 'Văn Miếu – Quốc Tử Giám', 70000, 60, 'Đống Đa', NULL, NULL,
 'Mức phí mới HĐND Hà Nội 70.000 (Nhân Dân 07/12/2023); vietnamtourism (11/10/2026) và greensm ghi 30.000',
 'https://nhandan.vn/ocop/infographic-muc-phi-tham-quan-moi-cac-danh-lam-thang-canh-di-tich-lich-su-cua-ha-noi-post786339.html'),
('00000000-0000-4000-8000-00000000c012', 'ticket', 'Hà Nội', 'Hoàng thành Thăng Long', 100000, 90, 'Ba Đình', NULL, NULL,
 '100.000 (Nhân Dân, greensm); vietnamtourism ghi 60.000',
 'https://nhandan.vn/ocop/infographic-muc-phi-tham-quan-moi-cac-danh-lam-thang-canh-di-tich-lich-su-cua-ha-noi-post786339.html'),
('00000000-0000-4000-8000-00000000c013', 'ticket', 'Hà Nội', 'Nhà tù Hỏa Lò', 50000, 60, 'Hoàn Kiếm', NULL, NULL,
 '50.000 (Nhân Dân); vietnamtourism ghi 40.000',
 'https://nhandan.vn/ocop/infographic-muc-phi-tham-quan-moi-cac-danh-lam-thang-canh-di-tich-lich-su-cua-ha-noi-post786339.html'),
('00000000-0000-4000-8000-00000000c014', 'ticket', 'Hà Nội', 'Hồ Gươm – Đền Ngọc Sơn', 50000, 60, 'Hoàn Kiếm', NULL, NULL,
 'Đền Ngọc Sơn 50.000 (Nhân Dân); vietnamtourism ghi 15.000; dạo hồ miễn phí',
 'https://nhandan.vn/ocop/infographic-muc-phi-tham-quan-moi-cac-danh-lam-thang-canh-di-tich-lich-su-cua-ha-noi-post786339.html'),
('00000000-0000-4000-8000-00000000c015', 'ticket', 'Hà Nội', 'Bảo tàng Dân tộc học Việt Nam', 40000, 120, 'Cầu Giấy', NULL, NULL,
 '40.000/lượt (17/08/2025)',
 'https://vinwonders.com/vi/wonderpedia/news/bao-tang-dan-toc-hoc-viet-nam/'),
('00000000-0000-4000-8000-00000000c016', 'ticket', 'Hà Nội', 'Múa rối nước Thăng Long', 150000, 60, 'Hoàn Kiếm', NULL, NULL,
 '100.000–150.000 (11/10/2026)',
 'https://www.vietnamtourism.com/vi/du-lich-ha-noi-huong-dan-toan-dien-e-kham-pha-thu-o-ngan-nam-van-hien'),
('00000000-0000-4000-8000-00000000c017', 'ticket', 'Hà Nội', 'Chùa Một Cột', 0, 30, 'Ba Đình', NULL, NULL,
 'Khách Việt miễn phí, khách nước ngoài 25.000 (trang đăng 11/12/2024)',
 'https://www.greensm.com/vn-vi/news/ve-vao-lang-bac'),

-- ===== Sa Pa (từ TP.HCM: bay ra Hà Nội rồi xe limousine) =====
('00000000-0000-4000-8000-00000000e002', 'flight', 'Sa Pa', 'Máy bay TP.HCM – Hà Nội + limousine Hà Nội – Sa Pa (khứ hồi)', 3400000, NULL, NULL, 450, 'TP.HCM',
 'Máy bay khứ hồi 2.700.000 (như Hà Nội) + limousine 350.000 một chiều, 4 giờ 45 – 6 giờ (vietnamtourism.com/vi/transport/hanoi-sapa, 24/10/2026)',
 'https://www.vietnamtourism.com/vi/transport/hanoi-sapa'),
('00000000-0000-4000-8000-00000000e010', 'ticket', 'Sa Pa', 'Cáp treo Fansipan (khứ hồi)', 850000, 300, 'Mường Hoa', NULL, NULL,
 '850.000 người lớn (10/03/2026); trang 20/09/2026 ghi khoảng 800.000',
 'https://sunparadiseland.com/SunParadiseLandSaPa/tin-tuc/gia-ve-cap-treo-fansipan-2026-moi-nhat-cap-nhat-chi-tiet-cho-du-khach-17572'),
('00000000-0000-4000-8000-00000000e011', 'ticket', 'Sa Pa', 'Tàu hỏa leo núi Mường Hoa', 200000, 30, 'Trung tâm', NULL, NULL,
 '200.000/người (10/03/2026)',
 'https://sunparadiseland.com/SunParadiseLandSaPa/tin-tuc/gia-ve-cap-treo-fansipan-2026-moi-nhat-cap-nhat-chi-tiet-cho-du-khach-17572'),
('00000000-0000-4000-8000-00000000e012', 'ticket', 'Sa Pa', 'Núi Hàm Rồng', 70000, 120, 'Trung tâm', NULL, NULL,
 'Khoảng 70.000 (20/09/2026)',
 'https://sunparadiseland.com/SunParadiseLandSaPa/tin-tuc/di-sa-pa-2-ngay-1-dem-gia-bao-nhieu-goi-y-muc-ngan-sach-cu-the-29204'),
('00000000-0000-4000-8000-00000000e013', 'ticket', 'Sa Pa', 'Thác Bạc', 20000, 60, 'Đèo Ô Quy Hồ', NULL, NULL,
 'Khoảng 20.000 (20/09/2026)',
 'https://sunparadiseland.com/SunParadiseLandSaPa/tin-tuc/di-sa-pa-2-ngay-1-dem-gia-bao-nhieu-goi-y-muc-ngan-sach-cu-the-29204'),
('00000000-0000-4000-8000-00000000e014', 'ticket', 'Sa Pa', 'Thác Tình Yêu', 75000, 150, 'Đèo Ô Quy Hồ', NULL, NULL,
 'Khoảng 75.000 (20/09/2026)',
 'https://sunparadiseland.com/SunParadiseLandSaPa/tin-tuc/di-sa-pa-2-ngay-1-dem-gia-bao-nhieu-goi-y-muc-ngan-sach-cu-the-29204'),

-- ===== Vũng Tàu (gần: chỉ xe) =====
('00000000-0000-4000-8000-00000000f001', 'bus', 'Vũng Tàu', 'Vé xe limousine TP.HCM – Vũng Tàu (khứ hồi)', 500000, NULL, NULL, 150, 'TP.HCM',
 'Limousine 180.000–250.000/vé, 2–2,5 giờ (18/09/2026); vinwonders ghi khoảng 250.000/chiều',
 'https://www.vietnamtourism.com/vi/vung-tau-bai-bien-ma-dan-sai-gon-thuc-su-i'),
('00000000-0000-4000-8000-00000000f010', 'ticket', 'Vũng Tàu', 'Tượng Chúa Kitô Vua', 0, 90, 'Núi Nhỏ', NULL, NULL,
 'Miễn phí, leo khoảng 800 bậc (18/09/2026)',
 'https://www.vietnamtourism.com/vi/vung-tau-bai-bien-ma-dan-sai-gon-thuc-su-i'),
('00000000-0000-4000-8000-00000000f011', 'ticket', 'Vũng Tàu', 'Hải đăng Vũng Tàu', 0, 60, 'Núi Nhỏ', NULL, NULL,
 'Miễn phí (18/09/2026)',
 'https://www.vietnamtourism.com/vi/vung-tau-bai-bien-ma-dan-sai-gon-thuc-su-i'),
('00000000-0000-4000-8000-00000000f012', 'ticket', 'Vũng Tàu', 'Bạch Dinh', 30000, 60, 'Bãi Trước', NULL, NULL,
 '30.000 (18/09/2026)',
 'https://www.vietnamtourism.com/vi/vung-tau-bai-bien-ma-dan-sai-gon-thuc-su-i'),
('00000000-0000-4000-8000-00000000f013', 'ticket', 'Vũng Tàu', 'Hồ Mây Park (gồm cáp treo)', 500000, 300, 'Núi Lớn', NULL, NULL,
 'Người lớn 500.000 (12/07/2026)',
 'https://sunparadiseland.com/SunParadiseLandVungTau/tin-tuc/gia-ve-ho-may-park-moi-nhat-va-kinh-nghiem-vui-choi-tron-ven-28997'),
('00000000-0000-4000-8000-00000000f014', 'ticket', 'Vũng Tàu', 'Thích Ca Phật Đài', 0, 60, 'Núi Lớn', NULL, NULL,
 'Miễn phí (18/09/2026)',
 'https://www.vietnamtourism.com/vi/vung-tau-bai-bien-ma-dan-sai-gon-thuc-su-i');

-- Ở và ăn: mỗi người mỗi ngày. Đà Nẵng giữ số agent đã tra (có nguồn, 01/12).
INSERT INTO price_estimates (destination, category, per_person_per_day, source_url) VALUES
    -- 2-3 sao/homestay 300.000–1.000.000/phòng/đêm → 600.000 ÷ 2; ăn 150.000–500.000/người/ngày (17/12/2025)
    ('Nha Trang', 'stay', 300000, 'https://vinwonders.com/vi/wonderpedia/news/tong-hop-chi-phi-du-lich-nha-trang-tu-tuc-va-theo-tour-chi-tiet/'),
    ('Nha Trang', 'food', 300000, 'https://vinwonders.com/vi/wonderpedia/news/tong-hop-chi-phi-du-lich-nha-trang-tu-tuc-va-theo-tour-chi-tiet/'),
    -- 3 sao 600.000–1.000.000/đêm → 800.000 ÷ 2; ăn quán địa phương 200.000, tầm trung 300.000
    ('Phú Quốc', 'stay', 400000, 'https://momo.vn/blog/kinh-nghiem-du-lich-phu-quoc-tu-tuc-a-den-z-c101dt203'),
    ('Phú Quốc', 'food', 300000, 'https://momo.vn/blog/kinh-nghiem-du-lich-phu-quoc-tu-tuc-a-den-z-c101dt203'),
    -- Phố Cổ phòng riêng tiết kiệm 400.000–700.000/đêm → 550.000 ÷ 2 (03/10/2026)
    ('Hà Nội', 'stay', 280000, 'https://www.vietnamtourism.com/vi/nen-o-au-tai-ha-noi-nhung-khu-pho-tot-nhat-cho-moi-ngan-sach'),
    -- Ăn: món 15.000–250.000/món (11/10/2026); ước 3 bữa tầm trung
    ('Hà Nội', 'food', 250000, 'https://www.vietnamtourism.com/vi/du-lich-ha-noi-huong-dan-toan-dien-e-kham-pha-thu-o-ngan-nam-van-hien'),
    -- Homestay 150.000–400.000/người/đêm; quán địa phương 50.000–150.000/bữa × 3 (20/09/2026)
    ('Sa Pa', 'stay', 300000, 'https://sunparadiseland.com/SunParadiseLandSaPa/tin-tuc/di-sa-pa-2-ngay-1-dem-gia-bao-nhieu-goi-y-muc-ngan-sach-cu-the-29204'),
    ('Sa Pa', 'food', 300000, 'https://sunparadiseland.com/SunParadiseLandSaPa/tin-tuc/di-sa-pa-2-ngay-1-dem-gia-bao-nhieu-goi-y-muc-ngan-sach-cu-the-29204'),
    -- Homestay/căn hộ 500.000–1.200.000/đêm → 850.000 ÷ 2 (17/04/2026); ăn tầm trung 300.000–500.000/ngày (18/09/2026)
    ('Vũng Tàu', 'stay', 420000, 'https://mia.vn/cam-nang-du-lich/du-lich-vung-tau-12052'),
    ('Vũng Tàu', 'food', 300000, 'https://www.vietnamtourism.com/vi/vung-tau-bai-bien-ma-dan-sai-gon-thuc-su-i')
-- Nha Trang / Vũng Tàu đã có giá ăn uống giả lập từ 0013_seed_destinations: ghi đè bằng giá có nguồn.
ON CONFLICT (destination, category) DO UPDATE
    SET per_person_per_day = EXCLUDED.per_person_per_day, source_url = EXCLUDED.source_url;
