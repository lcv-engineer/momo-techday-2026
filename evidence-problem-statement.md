# Evidence cho Problem Statement: Lừa đảo thao túng tâm lý (APP Fraud) & Fraud-Ops

> Thu thập ngày 22/11/2026. Mỗi nhận định trong Problem Statement được đối chiếu với nguồn công khai và chấm độ mạnh của bằng chứng.
> **Mức độ:** 🟢 Mạnh (số liệu chính thức hoặc nhiều nguồn độc lập) · 🟡 Trung bình (một nguồn, hoặc khảo sát/tự công bố) · 🔴 Yếu/thiếu · ⚠️ Bị phản bác một phần (cần sửa nhận định).
> Số liệu do doanh nghiệp tự công bố được ghi rõ "(tự công bố)".

---

## 0. Phát hiện quan trọng nhất: MoMo đã làm khá nhiều, phải định vị lại bài toán

Giám khảo là đội ngũ đang vận hành chính các hệ thống dưới đây. Problem Statement **không được** mô tả như thể MoMo chưa có gì.

| MoMo đã có (theo thông cáo/báo chí, tự công bố) | Nguồn |
|---|---|
| Hàng chục mô hình AI chấm điểm rủi ro mỗi giao dịch trong 100–300 ms, dùng hơn 1.000 tín hiệu (thiết bị, vị trí, lịch sử, người nhận) | SGGP 29/05/2026; MoMo 14/05/2026 |
| **Graph Network** nối tài khoản, thiết bị, IP, vị trí | MoMo 14/05/2026 |
| Cảnh báo **tài khoản nhận tiền** bằng AI theo 3 mức Xanh/Vàng/Đỏ (danh sách cơ quan nhà nước + phản ánh cộng đồng + mô hình hành vi). Đang "thử nghiệm" từ 10/07/2025 | MoMo 10/07/2025 |
| Tính năng **Phản ánh giao dịch rủi ro** và báo cáo STK/SĐT lừa đảo | MoMo 10/07/2025; Bản tin ATBM Q2/2026 |
| "Khoảng nghỉ kỹ thuật số": AI tạm dừng giao dịch bất thường, ví dụ vừa vay xong đã chuyển ngay | Bản tin ATBM Q2/2026 |
| Flashmask trong eKYC để phát hiện deepfake và giả mạo khuôn mặt | MoMo 14/05/2026 |
| Hợp tác với Cục A05, Bộ Công an, để kết nối thông tin và cảnh báo sớm (không nêu cơ chế cụ thể) | MoMo 09/07/2026 |
| **Số liệu tự công bố:** khoảng 29.000 giao dịch bất thường/ngày; hơn 10.000 người dùng/ngày được cảnh báo chủ động; **99,5% người nhận cảnh báo dừng lại**; khoảng 44 tỷ đồng/ngày, hay hơn 15.000 tỷ đồng/năm, được bảo vệ | các nguồn trên |

**Khoảng trống chính MoMo tự thừa nhận** (tham luận DTF 2026, MoMo 14/05/2026):
- Nền tảng tài chính **chỉ thấy "phút thứ 89"** của vụ lừa. Toàn bộ quá trình thao túng trước đó diễn ra ở nơi khác: cuộc gọi, Zalo, Facebook, Telegram.
- Dòng tiền rời đi rất nhanh.
- Truy vết liên nền tảng mất nhiều thời gian.
- Mô hình "liên minh phòng thủ chủ động" mới ở dạng đề xuất, chưa triển khai.

**Không tìm thấy** tính năng nào của MoMo cho: (a) hỗ trợ nạn nhân **sau khi** đã mất tiền; (b) người thân hoặc người giám hộ; (c) công cụ AI giúp Fraud-Ops gom chiến dịch và sinh luật chặn từ bằng chứng phi cấu trúc. Lưu ý: không tìm thấy trên nguồn công khai không có nghĩa MoMo chắc chắn không có trong nội bộ.

➡️ **Hệ quả:** bài toán nên đặt vào **"phút 1–88"** (giai đoạn thao túng ngoài nền tảng), **"sau phút 90"** (giờ vàng sau khi mất tiền) và **tốc độ vận hành của Fraud-Ops với mẫu lừa mới**. Không nên đặt vào "cảnh báo tại bước chuyển tiền", vì MoMo đã làm và báo 99,5% hiệu quả.

---

## 1. Bối cảnh: quy mô lừa đảo ở Việt Nam 🟢

| Nhận định | Evidence | Mức |
|---|---|---|
| Thiệt hại rất lớn | **2024:** khoảng 18.900 tỷ đồng; cứ 220 người dùng smartphone thì có 1 nạn nhân (NCA) | 🟢 |
| | **2025:** khoảng 6.000 tỷ đồng trong 11 tháng (Bộ Công an); hơn 8.000 tỷ đồng cả năm (số liệu công bố tại Diễn đàn DTF 2026). Các nguồn dùng phạm vi khác nhau nên chỉ coi là ước tính | 🟡 |
| | GASA (2023): 29% người được hỏi từng mất tiền vì lừa đảo; ước tính 16,23 tỷ USD, khoảng 3,6% GDP. Mẫu 1.063 người nên chỉ là ước tính ngoại suy | 🟡 |
| | GASA Đông Nam Á 2025: 63% người trưởng thành gặp lừa đảo trong 12 tháng; Việt Nam thuộc nhóm phổ biến nhất | 🟡 |
| Kịch bản chủ đạo là thao túng con người | NCA 2025 (khảo sát 60.300 người, 1–18/12/2025): **mạo danh công an là hình thức phổ biến nhất năm 2025**. Bộ Công an cũng cảnh báo các kịch bản "việc nhẹ lương cao", đầu tư lợi nhuận cao, giả nhân viên điện lực | 🟢 |
| Lừa đảo đang công nghiệp hóa bằng AI | C4ADS/AP (02/2026): các ổ lừa đảo ở Đông Nam Á dùng AI để mở rộng quy mô. FBI IC3 2025: khoảng 893 triệu USD thiệt hại liên quan đến AI tại Mỹ. Chưa có số liệu deepfake riêng cho Việt Nam | 🟡 |

## 2. "Bảo vệ tài khoản không bảo vệ được con người bị thao túng" 🟢

| Nhận định | Evidence | Mức |
|---|---|---|
| Sinh trắc học giảm mạnh việc chiếm đoạt tài khoản | QĐ 2345/QĐ-NHNN: từ 01/07/2024, giao dịch trên 10 triệu đồng phải xác thực khuôn mặt. TT 17/2024: từ 01/01/2025 dừng giao dịch online với tài khoản chưa đối chiếu sinh trắc học. NHNN báo số vụ lừa đảo giảm khoảng 50–59% và tài khoản liên quan gian lận giảm 52% (NHNN tự đánh giá, số liệu các đợt không khớp nhau) | 🟢 |
| …nhưng **không chặn được việc nạn nhân tự nguyện chuyển tiền** | Cơ quan chức năng và ngân hàng cảnh báo: "xác thực khuôn mặt vô nghĩa nếu kẻ gian thuyết phục nạn nhân tự nguyện chuyển tiền". Kẻ gian còn lợi dụng chính việc "cập nhật sinh trắc học" làm kịch bản lừa (cảnh báo của VIB, MSB, Techcombank, hatinh.gov.vn) | 🟢 |
| Ở các nước dữ liệu tốt hơn, APP fraud vẫn tăng | UK Finance (Annual Fraud Report 2026, số liệu năm 2025): APP fraud **576,4 triệu bảng (+19%)**, 248.070 vụ, chiếm 32% tổng thiệt hại gian lận thanh toán. Riêng lừa đầu tư 221,5 triệu bảng (+40%). 66% số vụ bắt nguồn trực tuyến | 🟢 |
| Tài khoản trung gian vẫn mua bán được, kể cả vượt sinh trắc học | Ninh Bình (06/2025): đường dây khoảng 3.000 tài khoản, giá 0,5–3 triệu đồng/tài khoản, **dùng khuôn mặt AI để vượt xác thực** (VOH). Đà Nẵng (01/2026): bắt 35 đối tượng mua bán tài khoản. Nghị định 340/2025/NĐ-CP siết xử phạt mua bán, cho thuê tài khoản | 🟢 |

## 3. "Kẻ lừa dặn trước nạn nhân bỏ qua cảnh báo" 🟡 ⚠️

| Nhận định | Evidence | Mức |
|---|---|---|
| Nạn nhân bị "huấn luyện" để phớt lờ cảnh báo và nói dối ngân hàng | Which? (phỏng vấn sâu 20 nạn nhân chuyển khoản): kẻ lừa thường **coach và thao túng nạn nhân bỏ qua cảnh báo của ngân hàng**. ANZ (08/2026) cảnh báo xu hướng "scam coaching": kẻ lừa xây lòng tin trong nhiều ngày, dặn nạn nhân nói dối mục đích giao dịch | 🟡 (định tính, nước ngoài) |
| Cảnh báo chung chung dễ bị bỏ qua | Feedzai (nhà cung cấp): cảnh báo giống nhau cho mọi người nhận thì bị bấm qua nhanh. Đây là quan điểm vendor, không có thử nghiệm đối chứng | 🔴 |
| ⚠️ **"Popup tĩnh bị bỏ qua" tại MoMo** | MoMo tự công bố **99,5% người nhận cảnh báo AI dừng lại**. Không được khẳng định cảnh báo của MoMo vô hiệu | ⚠️ |

**Cách sửa nhận định:** cái đau thật nằm ở (1) các vụ **không được cảnh báo**, vì tài khoản trung gian mới hoặc kịch bản mới chưa có trong dữ liệu; và (2) nhóm **0,5% bị thao túng sâu**, những người vẫn chuyển dù đã được cảnh báo. Giả thuyết nhóm này chiếm phần lớn thiệt hại (vụ lớn, nhiều lần chuyển) là hợp lý nhưng **chưa có số liệu**. Nên hỏi BTC hoặc trình bày rõ đây là giả thuyết.

## 4. "Nạn nhân bị cô lập, người thân không biết" 🔴

| Nhận định | Evidence | Mức |
|---|---|---|
| Kẻ lừa ép giữ bí mật, cô lập nạn nhân | Có trong các kịch bản mạo danh công an ("không được nói với ai", dọa liên quan vụ án), được nhiều bài cảnh báo mô tả. FTC mô tả kẻ mạo danh cơ quan nhà nước tạo nỗi sợ và sự gấp gáp. **Chưa tìm được số liệu định lượng** về tỷ lệ nạn nhân bị yêu cầu giữ bí mật | 🔴 |
| Can thiệp "kéo nạn nhân lại" là cần thiết | Singapore (07/2025): luật mới cho cảnh sát quyền **tạm ngăn nạn nhân tự chuyển tiền** khi tin họ đang bị lừa, tức là nhà nước thừa nhận cảnh báo thôi là không đủ. Singapore Money Lock: hơn 61.000 tài khoản với hơn 5,4 tỷ SGD được khóa chủ động (02/2024) | 🟡 |

**Cần tự thu thập:** phỏng vấn 5–10 nạn nhân (qua các nhóm Facebook cảnh báo lừa đảo, hoặc người quen), hỏi: "Lúc chuyển tiền có ai bên cạnh không? Kẻ lừa có dặn giữ bí mật không?"

## 5. "Sau khi mất tiền, nạn nhân bơ vơ trong giờ vàng" 🟢

| Nhận định | Evidence | Mức |
|---|---|---|
| Có "giờ vàng" để phong tỏa | Các hướng dẫn pháp lý: báo trong **vài giờ đầu** để ngân hàng kịp phong tỏa thì khả năng thu hồi cao hơn rõ rệt; càng chậm, tiền càng bị chuyển qua nhiều tài khoản trung gian. Vendor ước tính vòng quay tài khoản trung gian từ **15 phút đến vài giờ** | 🟡 |
| Thủ tục phức tạp | Ngân hàng chỉ tạm đóng băng hoặc tra soát được; muốn cung cấp thông tin chủ tài khoản hoặc phong tỏa lâu dài **cần yêu cầu chính thức của công an**. Hồ sơ tố giác gồm đơn, CCCD, sao kê, ảnh chụp chat, link, STK nhận tiền | 🟢 |
| **Phần lớn nạn nhân không trình báo** | NCA 2025: **chỉ 32,12% nạn nhân báo cơ quan chức năng**, giảm so với 45,69% năm 2024 | 🟢 |
| Nạn nhân bị "lừa lần hai" | Cảnh sát cảnh báo các dịch vụ "hỗ trợ lấy lại tiền bị lừa" cũng là lừa đảo, thậm chí mạo danh Bộ Công an hỗ trợ lấy lại tiền | 🟢 |
| MoMo chưa có luồng hỗ trợ sau khi mất tiền | Không thấy trên 5 trang chính thức về an toàn bảo mật của MoMo | 🟡 |

➡️ Tỷ lệ báo cáo thấp **còn làm nghèo dữ liệu của Fraud-Ops**: 68% vụ không được báo thì không trở thành tín hiệu bảo vệ người kế tiếp. Đây là cầu nối mạnh giữa pain point của người dùng và của đội vận hành.

## 6. "Fraud-Ops chậm nối chiến dịch, sợ chặn nhầm" 🟡

| Nhận định | Evidence | Mức |
|---|---|---|
| Nối các báo cáo thành ổ nhóm là việc thủ công, chậm | Nghiên cứu tình huống của Edinburgh Business School (ngân hàng Anh): phát hiện tài khoản trung gian dựa vào tip từ ngân hàng khác hoặc công an, rồi **ghép thủ công** dữ liệu rời rạc, "tốn công và tốn thời gian" | 🟡 (định tính) |
| | MoMo tự nói "truy vết liên nền tảng mất nhiều thời gian"; liên minh phòng thủ chủ động chưa triển khai | 🟡 |
| Đồ thị giúp rút ngắn từ tuần xuống giờ | Datawalk, Linkurious, Kroll… **toàn số liệu vendor, chưa kiểm chứng** | 🔴 |
| Áp lực chặn nhầm | Chưa tìm được số liệu công khai về tỷ lệ chặn nhầm. Là pain point được thừa nhận rộng rãi trong ngành nhưng thiếu số liệu | 🔴 |

**Cần tự thu thập:** hỏi BTC hoặc đội MoMo trong FAQ (trước 27/11): thời gian trung bình từ báo cáo đầu tiên đến khi chặn một tài khoản hoặc mẫu lừa mới. Nếu không có, trình bày như giả thuyết và đo trong sandbox.

---

## 7. Evidence cho phần Solution (tiền lệ thực tế)

| Thành phần Solution | Tiền lệ | Ý nghĩa |
|---|---|---|
| **Đội quân nạn nhân ảo** | **O2 "Daisy"** (Anh, 11/2024): bà cụ AI giữ chân kẻ lừa tới 40 phút mỗi cuộc gọi, "lãng phí hàng trăm giờ" của kẻ lừa (O2 tự công bố). **Apate.ai + CommBank** (Úc, thí điểm từ 08/2024): bot hội thoại đa ngôn ngữ giữ chân kẻ lừa qua gọi điện và nhắn tin, **trích xuất kịch bản, tổ chức bị mạo danh, ví crypto, tài khoản đáng ngờ, rồi đẩy gần như thời gian thực vào hệ thống chống lừa đảo của ngân hàng**; cuộc dài nhất khoảng 54 phút (tự công bố) | Ý tưởng **đã được kiểm chứng ở quy mô ngân hàng lớn**, nhưng **chưa có ở Việt Nam và chưa nối vào luồng ví điện tử**. Giảm rủi ro "ý tưởng viển vông" khi giám khảo hỏi |
| **Người Thân / khóa tiền chủ động** | Singapore Money Lock; luật 07/2025 cho cảnh sát tạm ngăn chuyển tiền | Chứng minh mô hình "thêm ma sát có chủ đích" được người dùng chấp nhận |
| **Kẻ Lừa AI (Red Team)** | C4ADS 02/2026, Trend Micro: kẻ lừa đã dùng LLM để sản xuất kịch bản hàng loạt | Phòng thủ phải sinh kịch bản nhanh tương đương → lý do cần Red Team |
| **Điều Tra Viên / đồ thị** | MoMo đã có Graph Network trên dữ liệu giao dịch | Điểm mới phải là **đưa dữ liệu phi cấu trúc ngoài nền tảng (phút 1–88)** vào đồ thị, không phải làm lại graph |

---

## 8. Đề xuất sửa Problem Statement sau khi có evidence

1. **Bỏ** "popup tĩnh bị bỏ qua" như pain point chính. **Thay bằng:** "Hệ thống tại bước chuyển tiền đã rất mạnh (MoMo báo 99,5% dừng khi được cảnh báo), nhưng chỉ thấy *phút thứ 89*. Mẫu lừa mới và tài khoản trung gian mới chưa có trong dữ liệu sẽ lọt qua, và nhóm bị thao túng sâu vẫn chuyển tiền."
2. **Nhấn mạnh** hai khoảng trống có evidence tốt: (a) **chỉ 32% nạn nhân trình báo**, khiến dữ liệu bảo vệ cộng đồng rất mỏng; (b) **giờ vàng sau khi mất tiền** không có ai hỗ trợ, còn nạn nhân thì bị lừa lần hai.
3. **Hạ giọng** các nhận định chưa có số liệu (cô lập, thời gian xử lý của Fraud-Ops, tỷ lệ chặn nhầm). Ghi là "giả thuyết, sẽ kiểm chứng trong sandbox" thay vì khẳng định.
4. **Bổ sung evidence sơ cấp trong 2–3 ngày:** khảo sát nhanh khoảng 30 người (đã từng nhận hoặc bị lừa chưa, có báo không, vì sao không); phỏng vấn 5 nạn nhân; chụp lại trải nghiệm cảnh báo hiện tại trên app MoMo để làm "hiện trạng".
5. **Câu hỏi gửi BTC** (`techday@mservice.com.vn`, hạn 23:59 27/11/2026): có được mô phỏng luồng ví/chuyển tiền không; có dữ liệu hoặc API mẫu không; MoMo có chia sẻ được chỉ số vận hành nào (ví dụ thời gian từ báo cáo đến chặn) không.

---

## Nguồn

**Việt Nam: quy mô, kịch bản**
- [SGGP: Lừa đảo trực tuyến gây thiệt hại khoảng 18.900 tỷ đồng (NCA 2024)](https://www.sggp.org.vn/lua-dao-truc-tuyen-o-viet-nam-gay-thiet-hai-khoang-18900-ty-dong-post773272.html)
- [Tuổi Trẻ: Người Việt mất 18.900 tỉ đồng vì bị lừa đảo năm 2024](https://tuoitre.vn/nguoi-viet-mat-18-900-ti-dong-vi-bi-lua-dao-trong-nam-2024-20241216095908927.htm)
- [SGGP: Năm 2025 thiệt hại ước tính trên 6.000 tỷ đồng](https://www.sggp.org.vn/nam-2025-thiet-hai-do-lua-dao-truc-tuyen-o-viet-nam-uoc-tinh-tren-6000-ty-dong-post832336.html)
- [VietNamNet: Chỉ 32,12% nạn nhân báo cơ quan chức năng (NCA 2025)](https://vietnamnet.vn/chi-32-12-nan-nhan-bi-lua-dao-truc-tuyen-co-bao-co-quan-chuc-nang-2479618.html)
- [LSVN: Mạo danh công an là hình thức lừa đảo phổ biến nhất năm 2025](https://lsvn.vn/mao-danh-cong-an-la-hinh-thuc-lua-dao-pho-bien-nhat-nam-2025-a168055.html)
- [GASA: State of Scams in Vietnam 2023](https://gasa.org/knowledge-base/reports/state-of-scams-in-vietnam-report-2023)
- [GASA: 63% người Đông Nam Á gặp lừa đảo trong năm qua](https://gasa.org/knowledge-base/blog/new-study-reveals-63-of-southeast-asians-experienced-scams-in-past-year?hsLang=en)
- [Tiền Phong: Mất 2,5 tỷ vì kẻ giả danh nhân viên điện lực](https://tienphong.vn/mat-2-5-ty-dong-vi-bi-ke-gian-gia-danh-nhan-vien-dien-luc-du-cai-ung-dung-evn-gia-mao-post1781343.html)

**Sinh trắc học, tài khoản trung gian**
- [CafeF: Số vụ lừa đảo giảm 52% nhờ xác thực sinh trắc học](https://cafef.vn/so-vu-lua-dao-giam-52-nho-xac-thuc-sinh-trac-hoc-188261008134334757.chn)
- [Thị trường Tài chính Tiền tệ: Ngừng giao dịch trực tuyến với khách hàng chưa có sinh trắc học từ 1/1/2025](https://thitruongtaichinhtiente.vn/ngung-giao-dich-truc-tuyen-voi-khach-hang-chua-bo-sung-thong-tin-sinh-trac-hoc-tu-ngay-1-1-2025-63814.html)
- [Hà Tĩnh: Cẩn trọng trước chiêu trò lừa đảo khi xác thực sinh trắc học](https://hatinh.gov.vn/vi/bai-viet/can-trong-truoc-chieu-tro-lua-dao-khi-xac-thuc-sinh-trac-hoc)
- [VIB: Cảnh báo lừa đảo hướng dẫn cập nhật sinh trắc học](https://www.vib.com.vn/vn/tin-tuc/canh-bao-rui-ro/canh-bao-quan-trong-hanh-vi-lua-dao-huong-dan-cap-nhat-sinh-trac-hoc)
- [VOH: Chợ đen mua bán tài khoản ngân hàng](https://voh.com.vn/phap-luat/cho-den-mua-ban-tai-khoan-ngan-hang-gia-toi-hang-chuc-trieu-dong-618135.html)
- [Tạp chí Ngân hàng: Cơ chế phối hợp liên ngành điều tra lừa đảo trực tuyến](https://tapchinganhang.gov.vn/thiet-lap-co-che-phoi-hop-lien-nganh-trong-dieu-tra-xu-ly-toi-pham-lua-dao-truc-tuyen-trong-linh-vuc-ngan-hang-17429.html)
- [LSVN: Khuyến cáo không bán, cho thuê tài khoản ngân hàng](https://lsvn.vn/khuyen-cao-nguoi-dan-tuyet-doi-khong-ban-cho-thue-muon-tai-khoan-ngan-hang-a168532.html)

**Sau khi mất tiền**
- [Luật Minh Khuê: Bị lừa đảo qua mạng cần làm gì](https://luatminhkhue.vn/bi-lua-dao-qua-mang-can-lam-gi.aspx)
- [Báo Văn Hóa: Nghi vừa bị lừa, 30 phút đầu cần làm gì](https://baovanhoa.vn/nghi-vua-bi-lua-qua-tin-nhan-30-phut-dau-can-lam-gi-de-giu-tien.html)
- [CafeF: Cảnh giác "lừa đảo lần hai" sau khi mất tiền](https://cafef.vn/canh-giac-voi-lua-dao-lan-hai-sau-khi-mat-tien-188260831155826124.chn)
- [Nhân Dân: Mạo danh Bộ Công an hỗ trợ lấy lại tiền bị lừa](https://nhandan.vn/ocop/canh-bao-thu-doan-mao-danh-bo-cong-an-ho-tro-lay-lai-tien-bi-lua-post804831.html)

**MoMo**
- [MoMo: Bản tin An toàn Bảo mật số 1, Q2/2026](https://www.momo.vn/an-toan-bao-mat/ban-tin-so-1)
- [MoMo: Cảnh báo tài khoản nhận tiền với AI & Phản ánh giao dịch rủi ro (10/07/2025)](https://www.momo.vn/tin-tuc/thong-bao/an-tam-giao-dich-voi-2-tinh-nang-an-toan-bao-mat-7646)
- [MoMo: Cách làm khác biệt để bảo vệ người dùng số (14/05/2026)](https://www.momo.vn/tin-tuc/thong-cao-bao-chi/cach-lam-khac-biet-de-bao-ve-nguoi-dung-so-tu-8721)
- [SGGP: AI đọc vị kịch bản thao túng tâm lý trong 0,3 giây (29/05/2026)](https://www.sggp.org.vn/ai-doc-vi-kich-ban-thao-tung-tam-ly-trong-03-giay-giai-cuu-nguoi-dung-truoc-bay-lua-dao-post854985.html)
- [MoMo: Hợp tác với Bộ Công an đẩy lùi lừa đảo bằng AI (09/07/2026)](https://www.momo.vn/tin-tuc/thong-bao/momo-va-bo-cong-an-dong-hop-tac-day-lui-lua-dao-8893)

**Quốc tế: APP fraud, coaching, AI scam**
- [UK Finance: Annual Fraud Report 2026 press release](https://www.ukfinance.org.uk/news-and-insight/press-release/fraud-report-2026-press-release)
- [FinTech Futures: UK payment fraud losses topped £1.28bn in 2025](https://www.fintechfutures.com/financial-crime-fraud-prevention/uk-payment-fraud-losses-topped-1-28bn-in-2025-new-uk-finance-report-finds)
- [Which?: The psychology of scams](https://www.which.co.uk/policy/money/9245/the-psychology-of-scams-understanding-why-consumers-fall-for-app-scams)
- [ANZ: Warning on scam coaching trend (08/2026)](https://www.anz.com.au/newsroom/media/2026/august/anz-warns-of-troubling-scam-coaching-trend/)
- [Feedzai: góc nhìn về cảnh báo chung chung](https://feedzai.com/?p=127234)
- [FTC: Imposter scams Data Spotlight 2024](https://www.ftc.gov/business-guidance/blog/2024/04/new-ftc-data-spotlight-offers-illuminating-insights-impersonation-scams)
- [Malwarebytes: FBI, gần 900 triệu USD thiệt hại vì lừa đảo dùng AI](https://www.malwarebytes.com/blog/news/2026/06/americans-lost-nearly-900-million-to-ai-powered-scams-fbi-says)
- [C4ADS: Deceptive by Design (02/2026)](https://c4ads.org/issue-briefs/deceptive-by-design/)
- [Trend Micro: AI-powered scam assembly lines](https://www.trendmicro.com/vinfo/ru/security/news/cybercrime-and-digital-threats/reimagining-fraud-operations-the-rise-of-ai-powered-scam-assembly-lines)

**Fraud-Ops, đồ thị**
- [Edinburgh Business School: Fishing for Mules with Nets](https://crc.business-school.ed.ac.uk/sites/crc/files/2020-10/X88-Fishing-for-Mules-with-Nets-Schaefer.docx)
- [Linkurious: Money mule fraud (vendor)](https://linkurious.com/blog/money-mule-fraud/)
- [Neo4j: Mule account mitigation (vendor)](https://neo4j.com/developer/industry-use-cases/whitepapers/finserv/fraud/mule-account-mitigation/)

**Tiền lệ cho Solution**
- [TechCrunch: O2 AI granny scambaiter](https://techcrunch.com/2024/11/15/ai-granny-scambaiter-wastes-telephone-fraudsters-time-with-boring-chat)
- [ISPreview: O2 first insights from Daisy (01/2025)](https://www.ispreview.co.uk/index.php/2025/01/o2-uk-reveals-first-insights-from-ai-granny-created-to-waste-scammers-time.html)
- [Macquarie: AI chatbots outsmart scammers, pilot with CommBank](https://lighthouse.mq.edu.au/article/november-2024/ai-chatbots-outsmart-scammers-world-first-pilot-with-australias-largest-bank)
- [BankInfoSecurity: Australia banks deploy army of AI bots](https://www.bankinfosecurity.com/australia-banks-deploy-army-ai-bots-to-scam-scammers-a-29435)
- [MoneySense Singapore: Money Lock](https://www.moneysense.gov.sg/scams/moneylock/)
- [Yahoo/CNA: Over 61,000 Money Lock accounts](https://malaysia.news.yahoo.com/over-61000-money-lock-accounts-singapore-total-savings-over-s54-billion-set-up-nov-2023-110957209.html)
- [NTU: Banks and authorities now have more control over customers' accounts](https://www.ntu.edu.sg/business/news-events/news/story-detail/to-fight-scams-banks-and-the-authorities-now-have-more-control-over-customers'-accounts.-how-do-we-strike-a-balance-between-protection-and-overreach)
