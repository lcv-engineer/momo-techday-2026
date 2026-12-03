# Business: Thủ quỹ AI

> Viết 27/11/2026, cập nhật 28/11/2026 (gộp góp ý của thành viên trong đội: kế hoạch trước rồi mới góp, mua dịch vụ bằng tiền quỹ, xác nhận trước khi tất toán, ngoại lệ chia bill qua chat, mô hình kinh doanh). Dựa trên [idea-thu-quy-ai.md](idea-thu-quy-ai.md). **Đây là tài liệu business duy nhất**: thị trường, định vị, phản biện, quy tắc nghiệp vụ. Tech spec theo tài liệu này.
>
> Quy ước độ tin cậy: **[KĐ]** đã kiểm tra trên nguồn trong phiên này (link ở §14). **[SL]** suy luận, chưa kiểm chứng. **[CXN]** chưa xác nhận, phải kiểm tra trong app hoặc hỏi MoMo/BTC. Số có ⚙ là mặc định đề xuất, chủ quỹ chỉnh được. Mục §13 liệt kê các mặc định nhỏ đã điền nhưng chưa được đội chốt.

---

## 1. Tóm tắt một trang

**Một câu:** *Quỹ của MoMo giữ tiền. Thủ quỹ AI giữ quan hệ.*

**Vấn đề.** Người đứng ra thu tiền nhóm là người khổ nhất: nhắc từng người, dò sao kê, ngại đòi vì sợ mất lòng. Một khoản chi mập mờ là cả nhóm nghi ngờ. Sau chuyến đi, ngồi cộng trừ ai ăn gì, ai ứng bao nhiêu lại thêm một lần khó xử.

**MoMo đã có gì** (chi tiết và nguồn ở §2.1). Quỹ (trước 07/2025 tên Quỹ Nhóm) lo phần **giữ tiền**: góp bằng ví hoặc QR ngân hàng, lịch sử thu chi cho thành viên xem, chủ quỹ tạo lời nhắc định kỳ, chủ quỹ dùng quỹ để thanh toán và chuyển tiền, quét VietQR bằng tiền quỹ, sinh lời qua Túi Thần Tài. Ngoài Quỹ, MoMo còn có Chia tiền với QR (tự cập nhật ai đã trả, nhưng có thông báo tạm ngừng một tính năng "Chia tiền" từ 31/08/2025), Chia sẻ hóa đơn điện nước, Quản lý chi tiêu có AI (cá nhân), MoMo Nhà Mình (gia đình, đang triển khai theo đợt), AI đọc ảnh hóa đơn tiện ích, và đặt vé xe, vé máy bay, phòng, vé khu vui chơi **[KĐ]**.

**Còn do người thủ quỹ làm tay** (không thấy trên các trang MoMo đã đọc): biết **từng người còn thiếu bao nhiêu** qua nhiều kỳ góp; nhắc **riêng từng người** đúng giọng của dịp; xử lý **người đang kẹt tiền** kín đáo; ghi **tiền mặt** có xác nhận; **giải trình** khoản chi và **xin ý kiến nhóm**; **lên kế hoạch và dự toán** chuyến đi rồi biến dự toán thành mức góp; **tách bill theo món** và **tất toán** cho công bằng. "Không thấy" không có nghĩa là chắc chắn chưa có; phải kiểm tra trong app (§12).

**Sản phẩm.** Thủ quỹ AI là một agent nằm trên Quỹ có sẵn. Nó **không làm lại phần MoMo đã có, chỉ lấp phần còn làm tay**. Tiền vẫn nằm trong Quỹ. Nguyên tắc gốc: **agent đề xuất, con người chốt**; mọi dòng tiền ra khỏi quỹ đều cần xác nhận.

**Câu chuyện xuyên suốt:** *agent đóng vai người khó tính để cả nhóm khỏi mất lòng*: đòi tiền, giữ kèo khi có người muốn bùng, gác cổng chi tiêu, và chốt sổ công bằng tới từng món ăn.

**MVP (hạn 02/12)** tập trung vào một hành trình trọn vẹn: **góp quỹ đi du lịch**, từ lúc lên kèo tới lúc hoàn tiền dư. Các dịp khác (cưới, tang, sinh nhật, gia đình) dùng chung lõi, chỉ đổi giọng và luật.

**MoMo được gì** (chi tiết §3.2): người dùng mới từ người góp ngoài MoMo, số dư nằm lại trong quỹ nhiều tháng, GMV đặt dịch vụ du lịch bằng tiền quỹ, người dùng quay lại app.

---

## 2. Thị trường và đối thủ

### 2.1 MoMo đã có gì (đối chiếu trang momo.vn ngày 27–28/11/2026)

| Tính năng | Chi tiết | Ngày trang | Còn thiếu so với Thủ quỹ AI |
|---|---|---|---|
| **Quỹ: góp** | Góp bằng nguồn tiền MoMo; quét QR từ app ngân hàng (nhóm từ 3 thành viên) | 12/03/2025; 11/12/2024 | Không thấy mã góp riêng từng người, không thấy đối soát thiếu/dư/trùng, không thấy tiền mặt |
| **Quỹ: minh bạch** | Hiện mọi giao dịch thu/chi cho thành viên tham gia (do chủ quỹ duyệt vào quỹ) | trang Quỹ (không ghi ngày); 08/11/2024 | Không thấy hóa đơn cho khoản chi, không thấy biểu quyết |
| **Quỹ: nhắc** | Chủ quỹ tạo lời nhắc góp quỹ định kỳ. Trang không nói nhắc riêng từng người hay cả nhóm | trang Quỹ | Không thấy nhắc riêng, tự dừng khi đủ, đổi giọng theo dịp |
| **Quỹ: chi** | Chủ quỹ dùng quỹ làm nguồn tiền để thanh toán dịch vụ, chuyển tiền; quét VietQR bằng tiền quỹ (trang không nói ai được quét) | 08/11/2024; 14/01/2026 | Thành viên có chi được không: chưa rõ (V6) |
| **Quỹ: trả vé bằng quỹ** | Khuyến mãi 17–28/04/2025: giảm 10k "khi thanh toán vé máy bay, vé xe khách, tàu lửa" khi chọn nguồn tiền là Quỹ Nhóm. Không nhắc khách sạn, không nói ai được trả | 17/04/2025 | Còn dùng được không, ai được trả: chưa rõ (V9) |
| **Quỹ: quyền** | Chủ quỹ "toàn quyền thiết lập, rút tiền, chuyển/nhận tiền", duyệt yêu cầu rút, khóa quỹ. Thành viên: góp, yêu cầu rút (chủ quỹ duyệt), xem lịch sử, rời quỹ | 09/07/2025; trang hỏi đáp | Không có đồng chủ quỹ. Bản tin 26/10/2026 ghi người dùng đang đề nghị "cơ chế đồng chủ Quỹ nhóm" |
| **Quỹ: sinh lời** | Chuyển vào Túi Thần Tài để sinh lời (08/01/2025); bài 09/07/2025 ghi lãi 4%/năm; thuế 4% trên tiền lời (08/01/2025) | như trên | — |
| **Quỹ: thưởng** | 20.000đ vào quỹ cho mỗi người dùng MoMo mới góp từ 20.000đ, từ 05/06/2025, có thể kết thúc sớm khi hết ngân sách. Không rõ còn chạy | 12/03/2025 | — |
| **Quỹ: hạn mức** | Các trang mâu thuẫn: 2 quỹ / 200 thành viên / 25 triệu mỗi quỹ (trang Quỹ) so với 10 quỹ / 100 triệu tổng (08/01/2025) và "lên đến 100 người" (25/04/2025) | | Chưa biết số nào đúng (V1) |
| **Chia tiền với QR** | Người dùng mọi app ngân hàng, ví quét để trả; "Cập nhật tự động những ai đã thanh toán", xem ở "Danh sách đã thu"; gửi lời nhắc cho bạn dùng MoMo. Nhập tổng tiền và số người, không thấy theo dõi số tiền từng người | 04/12/2024 | Thông báo 15/08/2025: từ 31/08/2025 "tạm ngừng triển khai tính năng Chia tiền và Nhận dịp đặc biệt tại mục Nhận tiền". Không nói có phải tính năng này không (V8). Một lần chia, không có nhiều kỳ, không có chi tiêu, không có tất toán |
| **Mẫu QR nhắc trả** | Bộ mẫu hình QR "nhắc trả" để chọn; không phải nhắc tự động | 06/11/2024 | — |
| **Chia sẻ hóa đơn** | Hóa đơn điện, nước chia sẻ tối đa 10 người, chia tiền một nút | 26/02/2024 | Dùng lại cho P1 gia đình, không làm lại |
| **Quản lý chi tiêu** | Cá nhân; nhập chi tiêu bằng chat với AI | trang không ghi ngày | Không phải nhóm |
| **MoMo Nhà Mình** | Kết nối tài khoản bố mẹ với con, báo cáo chi tiêu; đang triển khai theo đợt cho nhóm nhỏ | 19/05/2026 | Dùng lại cho P1 gia đình |
| **AI đọc hóa đơn** | Chụp ảnh hóa đơn (điện, internet, viễn thông) trong mục Thanh toán hóa đơn | 24/12/2024 | Không đọc từng món của bill ăn uống, không chia cho nhiều người |
| **Du lịch – Đi lại** | Vé xe, vé máy bay, tàu, phòng nghỉ, vé khu vui chơi | trang không ghi ngày | Trang không nói trả bằng quỹ được không |

**Kết luận:** MoMo đã có gần đủ **"cái két" và "sổ sách"**. Phần chưa có là **"người làm việc"**: theo dõi nghĩa vụ từng người qua nhiều kỳ, nhắc khéo, xử lý người kẹt, giải trình, lên kế hoạch, chia bill, tất toán. Thủ quỹ AI không làm lại cột trái, chỉ lấp cột phải.

### 2.2 Ngân hàng và ví khác trong nước

| Sản phẩm | Có gì | Ghi chú |
|---|---|---|
| **Techcombank** (Quỹ nhóm trong TCB Friend Banking) | Chủ quỹ mời thành viên, thành viên xem giao dịch **[KĐ: theo điều khoản]** | Chưa đọc chi tiết **[CXN]** |
| **HDBank** Quỹ nhóm | Tối đa 100 quỹ/khách, 100 thành viên/quỹ, hạn mức 100 triệu **[KĐ: theo một bài báo]** | Chưa đọc chi tiết **[CXN]** |
| **Cake** "Quỹ chung" | Có nhắc tới trên báo **[KĐ]** | Không có chi tiết **[CXN]** |
| **ZaloPay** | Chuyển tiền, lì xì trong Zalo **[KĐ]** | Không tìm thấy quỹ nhóm **[KĐ: tìm không ra, không có nghĩa là không có]** |

"Quỹ nhóm" đã là tính năng phổ thông ở ví và ngân hàng số **[SL]**. Cạnh tranh bằng việc giữ tiền thì không còn khác biệt.

### 2.3 Quốc tế (để biết người dùng đã quen với gì)

| Sản phẩm | Điểm chính | Bài học |
|---|---|---|
| **Splitwise** | Ghi nợ nhóm; "Simplify debts" gộp thành ít giao dịch nhất; bản miễn phí giới hạn số khoản/ngày và bị chê **[KĐ]** | Gộp nợ là mặc định người dùng mong đợi. Khóa tính năng cơ bản sau tường phí làm mất người dùng |
| **Tricount** (bunq mua lại) | Miễn phí, ảnh hóa đơn, offline, tự nhận hơn 17 triệu người dùng **[KĐ: tự công bố]** | Ảnh hóa đơn + chia đều là chuẩn tối thiểu |
| **Venmo Groups** (11/2023) | Thành viên nào cũng ghi được khoản chi, tự tính ai nợ ai, tối đa 30 người/nhóm **[KĐ]** | Cho mọi thành viên ghi khoản ứng |
| **Cash App Pools** (07/2025) | Đặt mục tiêu, chia sẻ link, người không dùng Cash App vẫn góp được **[KĐ]** | Cho người ngoài ví góp là vòng lặp tăng trưởng |
| **PayPal Money Pools** | Ra mắt 2017, đóng 11/2021, quay lại 11/2024 vì nhu cầu cao **[KĐ]** | Gom tiền thuần túy không đủ giữ chân |

Trong các sản phẩm đã đọc, chưa thấy sản phẩm nào làm trọn vòng **lên kế hoạch → gom theo kỳ → chi có biểu quyết → chia theo món → tất toán có xác nhận**, và đứng ra **đòi giúp**.

### 2.4 Vì sao nỗi đau này có thật
- Không tìm thấy khảo sát định lượng ở Việt Nam về việc ngại đòi tiền **[KĐ: tìm không ra]**. Báo chí có nhiều câu chuyện người cho vay không dám đòi vì nể nang **[KĐ]**.
- Ở Anh, 46% người không đòi lại tiền bạn bè nợ vì ngại **[KĐ: khảo sát được trích trên Yahoo]**. Chỉ dùng để minh họa.
- Bài MoMo 25/04/2025 tự nêu nỗi đau "không nhớ ai ứng trước, ai chưa trả ai" **[KĐ]**.
- **Việc cần làm:** khảo sát nhanh 30–50 người (V5). **Không đưa số tự đoán vào slide.**

---

## 3. Định vị và mô hình kinh doanh

### 3.1 Định vị
**Một câu:** *Quỹ của MoMo giữ tiền. Thủ quỹ AI giữ quan hệ.*

**Câu dài:** *Thủ quỹ AI đòi tiền giúp bạn, không ai mất lòng; giữ kèo đi chơi không ai bùng; chi tiền có hóa đơn và cả nhóm gật đầu; tới cuối, ai cũng bỏ ra đúng phần của mình.*

**Không phải:** một app chia tiền mới; một ví mới; một chatbot hỏi đáp.

| Người dùng | Cần gì | Thủ quỹ AI mang lại |
|---|---|---|
| Chủ quỹ (trưởng phòng, lớp trưởng, người tổ chức chuyến đi) | Thu đủ, đúng hạn, không phải đi đòi, không bị nghi ngờ | Agent nhắc, đối soát, làm báo cáo thay |
| Thành viên góp tiền | Biết tiền đi đâu, trả đúng phần mình | Hóa đơn từng khoản, biểu quyết khoản lớn, bảng số dư riêng |
| Thành viên đang kẹt tiền | Không bị lộ trước nhóm | Chia đợt, lùi hạn kín đáo (§8.3) |
| MoMo | Người dùng mới, số dư nằm lại, GMV | §3.2 |

### 3.2 Mô hình kinh doanh và chỉ số

| Đòn bẩy | Cơ chế | Chỉ số đo |
|---|---|---|
| **Người dùng mới** | Người góp qua QR ngân hàng được mời dùng MoMo để nhận hoàn tiền dư nhanh vào ví và xem báo cáo đầy đủ. Ghép với chương trình thưởng 20.000đ vào quỹ nếu còn chạy **[CXN]** | % người góp ngoài MoMo trở thành người dùng mới |
| **Số dư nằm lại** | Quỹ du lịch tích tiền nhiều tháng trong Túi Thần Tài; tiền dư chuyển sang quỹ chuyến sau | Số dư trung bình mỗi quỹ; số ngày tiền nằm trong quỹ |
| **GMV đặt dịch vụ** | Mua vé xe, vé máy bay, phòng, vé tham quan bằng tiền quỹ ngay trên MoMo (D13) | GMV du lịch trả từ quỹ |
| **Giữ chân** | Lời nhắc, báo cáo, bảng số dư đưa người dùng quay lại app; "Chuyến sau đi đâu?" sau Trip Wrapped | Số quỹ cùng nhóm tạo lại; % quỹ thu đủ đúng hạn |
| **Trải nghiệm chủ quỹ** | Agent làm phần nhắc và giải trình | Số tin nhắc chủ quỹ phải tự gửi, mục tiêu về gần 0 |

Sản phẩm tín dụng (Ví Trả Sau) **không phải đòn bẩy**: chỉ là lựa chọn người dùng tự bật (D4). Thước đo thành công là số người không trễ hạn, không phải số khoản vay.

---

## 4. Phản biện các quyết định lớn

Mỗi quyết định: ủng hộ, phản đối, kết luận.

### D1. Làm agent trên Quỹ có sẵn, hay làm sản phẩm riêng?
- **Ủng hộ:** MoMo đã có két, sổ sách, QR, sinh lời, đặt vé. Làm riêng thì phải giải thích lại những thứ đã có.
- **Phản đối:** giám khảo hỏi "MoMo có nhắc định kỳ, có Chia tiền với QR rồi, các bạn thêm gì?".
- **Kết luận:** làm trên Quỹ. Slide có bảng §2.1 "MoMo đã có / còn làm tay", nói thẳng. Không nhận là mình phát minh việc theo dõi ai đã trả: Chia tiền với QR đã làm cho một lần chia. Phần của mình là **nghĩa vụ từng người qua nhiều kỳ + nhắc riêng tự dừng khi đủ + giọng theo dịp + kế hoạch + chia bill + tất toán**.

### D2. Có khóa chi tiêu bằng biểu quyết không?
- **Ủng hộ:** một khoản chi mập mờ là cả nhóm nghi ngờ. Chủ quỹ hiện "toàn quyền thiết lập, rút tiền, chuyển/nhận tiền" **[KĐ: 09/07/2025]**, nên minh bạch chỉ là lời hứa.
- **Phản đối:** biểu quyết làm quỹ đứng hình khi cần đặt gấp. Chủ quỹ có thể thấy bị nghi ngờ. Quỹ đứng tên ai về pháp lý: chưa đọc điều khoản **[CXN]**.
- **Kết luận:** chế độ **"Quỹ minh bạch"** chủ quỹ tự bật lúc tạo quỹ; tắt phải qua biểu quyết; thành viên thấy huy hiệu. Khi bật, khoản vượt ngưỡng phải biểu quyết. **Để quỹ không bị treo: hết hạn biểu quyết mà không ai phản đối thì coi như đồng ý** (§6.5). Có lối chi gấp kèm quyền phản đối sau.

### D3. Có nêu tên người chưa đóng trước nhóm không?
- **Ủng hộ:** áp lực xã hội **[SL]**.
- **Phản đối:** ngược lời hứa "không ai mất lòng"; lộ người đang khó khăn. Luật Bảo vệ dữ liệu cá nhân 2025 có hiệu lực 01/01/2026 **[KĐ]**.
- **Kết luận:** **không nêu tên.** Nhóm thấy tiến độ và danh sách đã đóng (lịch sử giao dịch của Quỹ vốn đã cho thấy ai đã góp **[KĐ]**). Người đang chia đợt hiện là "đang hoàn thành phần góp", không hiện số tiền.

### D4. Có gợi ý vay / Ví Trả Sau không?
- **Ủng hộ:** quỹ đủ tiền; người kẹt có lối ra kín đáo.
- **Phản đối:** bị nhìn là "AI đẩy người dùng vay để đi chơi". Ví Trả Sau có phí khi chuyển trả góp (một trang MoMo ghi 3%/tháng **[KĐ: cần xác nhận còn hiệu lực]**). Người dùng đã phàn nàn bị quảng cáo vay **[KĐ: theo báo]**.
- **Kết luận:** **agent không bao giờ chủ động mời vay.** Khi thành viên tự nhắn "đang kẹt" hoặc bấm "Tôi cần thêm thời gian", agent đề xuất riêng theo thứ tự: (1) **chia đợt**; (2) **lùi hạn**; (3) Ví Trả Sau, chỉ khi họ tự chọn, có ghi rõ phí và kỳ trả. Dịp tang: không có (3). Không gợi ý quá 1 lần mỗi kỳ.

### D5. Tất toán qua quỹ hay chuyển thẳng cho nhau?
- **Kết luận:** **qua quỹ** là mặc định: một chỗ ghi nhận, báo cáo khớp. Quỹ đã bằng 0 mà còn nợ giữa các thành viên thì gộp nợ cho ít giao dịch nhất (như Splitwise **[KĐ]**), vẫn ghi vào báo cáo. **Agent không bao giờ tự chuyển tiền giữa các thành viên khi chưa có xác nhận** (§7.7).

### D6. P0 là du lịch có đúng không? Demo thế nào?
- **Ủng hộ:** du lịch dùng mọi phần lõi (kế hoạch, góp nhiều kỳ, mua dịch vụ, chi trong chuyến, chia bill, tất toán). Tiền nằm lâu trong quỹ, có GMV. 55% Gen Z coi ngân sách là yếu tố chính khi đi du lịch **[KĐ: khảo sát được trích trên Nhân Dân]**.
- **Phản đối:** demo du lịch dài.
- **Kết luận:** giữ P0 du lịch. P1 không có nút chọn dịp: agent suy dịp từ câu tạo quỹ, chủ quỹ sửa trên thẻ xác nhận. Dịp quyết định giọng và luật (tang: chủ quỹ duyệt tin, nhắc 1 lần, không Ví Trả Sau; sinh nhật: ẩn với người được tặng). Kỳ góp chỉ có một lần hoặc hằng tháng.
- **Thời lượng:** thể lệ cho **video tối đa 3 phút, phần quá 3 phút không được xem** **[KĐ: momo-techday-2026-research.md]**. Video phải vừa 3 phút; kịch bản dài hơn chỉ dùng cho thuyết trình trực tiếp nếu có.
- **Mạch demo:** lên kèo bằng một câu → kế hoạch + dự toán, cả nhóm vote → quỹ và QR hiện ra với mức góp tự tính, cả nhóm đồng ý giao kèo → giám khảo quét QR góp → tua 1 tháng: nhắc riêng người chưa góp, người kẹt được chia đợt kín đáo → "đủ tiền đặt homestay", vote, mua bằng tiền quỹ → trong chuyến: quét QR quán trả từ quỹ, chụp bill, nhắn "t với B uống bia thôi", agent hỏi lại một món → bảng số dư, mọi người bấm OK, tất toán, Trip Wrapped → tạo quỹ phúng viếng bằng một câu: agent nhận ra dịp tang, lời nhắc chờ chủ quỹ duyệt.

### D7. Agent được tự làm tới đâu?
- **Kết luận:** agent tự làm việc không đổi tiền và đã được đồng ý (nhắc theo lịch, khớp tiền có mã đúng, cảnh báo, báo cáo). Mọi việc làm thay đổi tiền phải có người bấm xác nhận. Danh sách ở §10.

### D8. Hạn mức của Quỹ
- Các trang MoMo ghi mâu thuẫn (§2.1), chưa biết số nào đúng (V1).
- **Kết luận:** tôn trọng trần, đặt trần ở cấu hình. Agent cảnh báo khi dự toán vượt trần và đề xuất **mua dịch vụ dần** khi quỹ đủ từng hạng mục (D13) để số dư không chạm trần. Nâng trần là đề xuất cho MoMo.

### D9. Giao kèo chống bùng kèo có quá gắt không?
- **Ủng hộ:** kèo du lịch hay chết vì có người hứa rồi bùng **[SL: chưa có số liệu; đưa vào V5]**. Ai đòi phần cọc người đó gây ra thì người đó mất lòng. Chưa thấy app nào đã đọc có tính năng này.
- **Phản đối:** "phạt bạn bè" nghe nặng; người rút vì lý do chính đáng bị thiệt.
- **Kết luận:** nhóm tự bật, luật ghi rõ và bấm đồng ý lúc lập quỹ. Mức mất **chỉ bằng thiệt hại thật** (phần cọc không hoàn lại của người đó), không có tiền phạt. Có người thay thì không mất gì. Chi tiết §7.3.

### D10. Cho thành viên quẹt chung từ quỹ có an toàn không?
- **Ủng hộ:** hết cảnh một người ứng rồi cả nhóm nợ; giao dịch MoMo tự có biên nhận; thêm giao dịch tại điểm bán.
- **Phản đối:** không trang MoMo nào nói thành viên được thanh toán bằng tiền quỹ; trang quyền lợi chỉ liệt kê thành viên được góp, yêu cầu rút, xem lịch sử, rời quỹ **[KĐ]**. Vậy đây là **đề xuất cho MoMo** (chờ V6). Thành viên có thể tiêu quá tay.
- **Kết luận:** làm, kèm bốn chốt chặn: chỉ trả cho điểm bán qua QR; hạn mức mỗi người mỗi ngày; mọi giao dịch hiện ngay cho nhóm; chỉ bật khi đang đi và Quỹ minh bạch đang bật. Chi tiết §7.6.

### D11. Chia bill: chia đều hay theo món?
- **Ủng hộ theo món:** bữa ăn hay lệch nhất (người không uống bia). Đây là chỗ AI đọc bill hiện rõ nhất.
- **Phản đối:** tính chi li bị coi là kẹt xỉ; bắt cả nhóm khai từng bữa thì phiền; OCR đọc sai.
- **Kết luận:** **lúc lập quỹ, nhóm chọn chế độ "Chia đều" hoặc "Theo món"**; từng bill vẫn đổi được. Mặc định chia đều cho **người có mặt**. **Không ai phải khai từng bữa**: chỉ khi có ngoại lệ mới nhắn vào nhóm ("t không uống bia", "trưa nay C không đi"), agent tự điều chỉnh. Agent **hỏi lại khi không chắc**, không tự đoán. Tổng phải khớp bill mới chốt. Chi tiết §7.6.

### D12. Kế hoạch trước rồi mới góp, hay góp trước rồi mới lên kế hoạch?
- **Ủng hộ kế hoạch trước:** người tổ chức thường đã biết đi đâu, bao nhiêu người, budget bao nhiêu. Dự toán chia ra thành mức góp thì ai cũng hiểu vì sao phải góp số đó. Câu lệnh demo của giám khảo đã có đủ thông tin.
- **Ủng hộ góp trước:** nhóm chưa biết đi đâu vẫn muốn bắt đầu tích tiền.
- **Kết luận:** **kế hoạch trước là luồng chính**: một câu → kế hoạch và dự toán → nhóm vote → dự toán thành mức góp. Nhóm chưa có điểm đến thì agent gợi ý tối đa 3 điểm vừa budget để người lên kèo chọn (§7.4).

### D13. Mua dịch vụ bằng tiền quỹ
- **Ủng hộ:** MoMo bán vé xe, vé máy bay, tàu, phòng, vé khu vui chơi **[KĐ]**, và đã có lúc cho trả vé máy bay, xe khách, tàu bằng nguồn tiền Quỹ Nhóm (khuyến mãi 04/2025 **[KĐ]**). Đây là GMV trực tiếp cho MoMo.
- **Phản đối:** chưa rõ hiện còn trả bằng quỹ được không, khách sạn có được không, ai được trả (V9). Đặt vé thật vượt phạm vi MVP.
- **Kết luận:** khi quỹ đủ tiền cho một hạng mục, agent báo "đủ tiền đặt homestay rồi, giá đang X"; **chủ quỹ bấm duyệt** mới đặt; khoản vượt ngưỡng thì cả nhóm biểu quyết. Hạng mục cần đặt sớm mà quỹ chưa đủ: chủ quỹ ứng, phần ứng tính là **đã góp thêm** của chủ quỹ. MVP dùng **danh mục dịch vụ và giá giả lập**, ghi rõ trên giao diện.

---

## 5. Vai trò và khái niệm

**Nhóm và chủ quỹ (quyết định 02/12):** chủ quỹ là **người tạo nhóm**, có vai trò ngay từ đầu (trước khi có kế hoạch). Chủ quỹ **thêm từng người** từ danh bạ vào nhóm; người chưa được thêm thấy "chưa ở trong nhóm, chờ chủ quỹ thêm" và chưa dùng agent của nhóm. **Chỉ chủ quỹ lên kế hoạch và đặt budget** (lên kèo, đổi điểm đến / số ngày / budget / thời gian). Đổi vé đi lại hay thêm / bỏ hạng mục thì ai cũng nhắn được, agent mở phiếu cho cả nhóm (§7.4). Thành viên nhắn những câu này thì agent **gửi đề xuất riêng cho chủ quỹ** (thẻ "Bình đề xuất: …" với nút "Lên kế hoạch" / "Bỏ qua"); thành viên vẫn bầu, góp ý, góp tiền như cũ. Demo bắt đầu với nhóm chỉ có chủ quỹ (An).

| Vai trò | Được làm |
|---|---|
| **Chủ quỹ** | Mọi thao tác: đặt mức góp, ghi tiền mặt, tạo khoản chi, duyệt mua dịch vụ, bật Quỹ minh bạch, duyệt tin nhắn dịp tang, tất toán. Thấy chi tiết ai chưa đóng |
| **Đồng quản lý** ⚙ (tối đa 2) | Như chủ quỹ, trừ tất toán và xóa thành viên. (Có nhu cầu thật: bản tin MoMo 26/10/2026 ghi người dùng đề nghị "cơ chế đồng chủ Quỹ nhóm" **[KĐ]**) |
| **Thành viên** | Góp, xem bảng thu chi, bỏ phiếu, chụp bill, ghi khoản ứng, nhắn ngoại lệ, xác nhận bảng số dư của mình, nhắn riêng với agent |
| **Người được tặng** | Không thấy quỹ cho tới khi trao quà |
| **Người góp ngoài MoMo** | Góp qua QR ngân hàng; chưa có quyền bỏ phiếu cho tới khi có tài khoản MoMo **[SL; CXN]** |

| Khái niệm | Nghĩa |
|---|---|
| **Kỳ góp** | Một lần thu. Quỹ một lần có 1 kỳ; quỹ du lịch/gia đình có 1 kỳ mỗi tháng |
| **Nghĩa vụ** | Số tiền một người phải góp trong một kỳ, có hạn |
| **Khoản góp** | Tiền thực nhận, từ ví, QR ngân hàng, hoặc tiền mặt đã được người góp xác nhận |
| **Tín dụng thành viên** | Tiền đã đưa vượt nghĩa vụ (dư, trùng, ứng trước). Trừ vào kỳ sau hoặc hoàn khi tất toán |
| **Dự toán** | Tổng chi phí ước tính của chuyến đi theo hạng mục, cộng dự phòng |
| **Người có mặt** | Những người tham gia một khoản chi; mặc định là cả nhóm, đổi bằng ngoại lệ |
| **Món chung / món riêng** | Món chung chia cho người có mặt (lẩu, bia, homestay); món riêng tính cho người gọi (ly cà phê) |
| **Phần chịu (đã tiêu)** | Tổng phần mỗi người phải gánh trong các khoản chi |
| **Số dư từng người** | Đã góp − đã tiêu. Dương: được hoàn. Âm: còn thiếu |
| **Tất toán** | Đóng quỹ: mọi người xác nhận bảng số dư, hoàn dư, thu phần thiếu, gửi báo cáo |

---

## 6. Quy tắc lõi (mọi loại quỹ)

### 6.1 Vòng đời
`nháp` → (chủ quỹ xác nhận) → `đang thu` → `đang chi` → `chờ xác nhận tất toán` → `đóng`. Hủy khi chưa có khoản chi: hoàn 100% đúng số từng người đã góp. Đã chi thì không hủy, chỉ tất toán.

### 6.2 Tạo quỹ bằng lời
Ví dụ: *"Góp quà cưới Minh, mỗi người 500k, hạn thứ 6"* hoặc *"Nhóm 5 người đi Đà Lạt 3 ngày 2 đêm, budget 3tr/người, đi tháng 3"* (quỹ du lịch đi qua kế hoạch trước, §7.4).

| Thông tin | Nếu thiếu |
|---|---|
| Mục đích, loại quỹ, dịp | Agent suy từ câu ("cưới" → một lần, giọng vui); không chắc thì hỏi. Hiện trên thẻ xác nhận để chủ quỹ sửa; không có nút đổi dịp riêng |
| Thành viên | Agent hỏi "cả phòng" là nhóm nào |
| Mức góp: mỗi người X / tổng Y chia đều (làm tròn lên 1.000đ) / tùy tâm / từ dự toán (du lịch) | Agent hỏi |
| Hạn hoặc lịch góp hằng tháng | Quỹ một lần: 7 ngày ⚙ |
| Cách chia bill: Chia đều / Theo món | Chia đều ⚙ |
| Người được tặng | Có tên trong câu và thuộc nhóm → loại khỏi danh sách góp, ẩn quỹ với họ (agent hỏi xác nhận) |
| Quỹ minh bạch | Hỏi chủ quỹ có bật không (D2) |

**Lên kèo du lịch (quyết định 30/11):** thành viên của quỹ du lịch là **những người sẽ đi**.
- Câu nói số người khác số người trong nhóm ("cho nhóm 4 người" mà nhóm có 5) → agent hỏi **"Ai đi chuyến này?"**, kèm danh sách tick sẵn cả nhóm. Người lên kèo luôn đi. Quỹ và dự toán tính theo người được chọn.
- Budget: câu ghi "/người", "mỗi người" → budget mỗi người; ghi "cả nhóm", "tổng" → budget cả nhóm, code chia đều theo số người đi. Câu chỉ ghi số tiền ("budget 6tr") → agent hỏi bằng 2 nút **"Cho cả nhóm" / "Mỗi người"**.
- Câu trả lời là nút bấm, đi thẳng tới code, không phải gõ lại câu.

Agent hỏi tối đa 2 câu, phần còn lại dùng mặc định và hiện rõ trên **thẻ xác nhận**. Không tạo quỹ khi chưa bấm xác nhận. Sau khi tạo: agent soạn tin mời kèm link và QR để chủ quỹ **chia sẻ ra Zalo / Messenger**.

**Khung chat của Quỹ (trong MoMo):** mọi trao đổi về tiền diễn ra ở đây, không phải trong Zalo: thẻ nhắc, thẻ biểu quyết, thẻ xác nhận, ảnh bill và phần chia, ngoại lệ ("t với Bình uống bia thôi"), agent hỏi lại món chưa rõ, báo cáo, tất toán. Không thay Zalo: chuyện phiếm vẫn ở Zalo, agent chỉ gửi link / ảnh (bản đồ hành trình, báo cáo) ra ngoài để kéo mọi người về Quỹ. Vì vậy không phụ thuộc API Zalo; tin nhắn gắn sẵn với quỹ, bill và thành viên. Ai không muốn gõ vẫn bấm chọn món của mình trên màn bill. MoMo hiện có khung chat trong Quỹ chưa: **[CXN]**; MVP giả lập khung chat này.

### 6.3 Góp tiền và đối soát
Mỗi người có **mã góp riêng** mỗi kỳ, nằm trong QR và nội dung chuyển khoản (cần MoMo sinh được QR nội dung riêng từng người, V2).

**Thứ tự khớp:** (1) mã đúng → khớp ngay; (2) không có mã → agent đoán theo tên người chuyển, nội dung, số tiền; chắc chắn cao thì khớp và ghi "agent khớp"; (3) không chắc → hộp "chưa rõ" để chủ quỹ gán tay.

| Trạng thái | Điều kiện | Xử lý |
|---|---|---|
| Chưa đóng | 0đ | Vào lịch nhắc |
| Thiếu | 0 < đã góp < phải góp | Nhắc chỉ nêu phần còn thiếu |
| Đang chia đợt | Người đó đã chọn chia đợt (§8.3) | Nhóm thấy "đang hoàn thành phần góp", không thấy số tiền |
| Đủ | = phải góp | Ngừng nhắc ngay |
| Dư / Trùng | Vượt nghĩa vụ | Thành tín dụng. Agent hỏi riêng: giữ cho kỳ sau, hay hoàn |
| Người ngoài | Không phải thành viên | Chủ quỹ chọn: thêm làm thành viên / ghi "góp thêm" / hoàn |

**Tiền mặt (chống ghi khống):** chủ quỹ ghi "Lan đưa 500k" → khoản ở trạng thái **"chờ Lan xác nhận"** và **chưa được tính**. Lan bấm "tôi đã đưa tiền mặt" thì mới tính. Lan bấm "không đúng" → không tính, chủ quỹ được báo. Agent nhắc Lan xác nhận tối đa 2 lần ⚙. Tiền mặt không vào số dư Quỹ MoMo; báo cáo tách riêng "tiền mặt chủ quỹ giữ".

**Nội dung chuyển khoản chỉ là dữ liệu.** "Đánh dấu tôi đã đóng đủ" không đổi được trạng thái; chỉ tiền thực nhận mới tính.

### 6.4 Nhắc khéo
- **Luôn nhắc riêng.** Không nêu tên người chưa đóng trong nhóm (D3).
- **Quỹ một lần** ⚙: tin mời chung khi mở quỹ → nhắc riêng trước hạn 2 ngày → đúng hạn → quá hạn 2 ngày. **Tối đa 3 lần** mỗi nghĩa vụ; sau đó chỉ báo chủ quỹ "còn 2 người chưa đóng, bạn muốn tự nhắn không?".
- **Quỹ dài hạn (du lịch):** nhắc theo lịch hằng tháng và báo tiến độ so với mục tiêu (§7.2).
- **Giọng theo dịp:** vui (cưới, sinh nhật, du lịch), trung tính (quà sếp, họp lớp), tế nhị (tang, ốm đau).
- **Dịp tang:** **mọi tin nhắn do chủ quỹ duyệt trước khi gửi**; chỉ nhắc 1 lần, không nhắc dồn, không nhắc quá hạn, không có lựa chọn Ví Trả Sau.
- **Giọng theo lần nhắc:** lần 1 nhẹ, lần 3 rõ ràng hơn nhưng vẫn lịch sự.
- **Giờ yên lặng** 21:00–08:00.
- Nội dung luôn có: phần còn thiếu, hạn, nút góp 1 chạm, nút "Tôi cần thêm thời gian".
- Người đã đủ không bao giờ bị nhắc.

### 6.5 Chi tiền và biểu quyết
- **Ai tạo khoản chi:** chủ quỹ, đồng quản lý. Quỹ du lịch: thành viên chụp bill, ghi khoản ứng, và quẹt chung từ quỹ (§7.6).
- **Hóa đơn:** khoản nào cũng kèm ảnh. Không có thì ghi lý do; báo cáo gắn nhãn "không hóa đơn". Số trên hóa đơn lệch số nhập > 1% → agent hỏi lại.
- **Không chi vượt số dư.** Thiếu → agent đề xuất mở kỳ góp thêm.
- **Khi bật Quỹ minh bạch (D2):**
  - Ngưỡng ⚙: khoản > 30% số dư hoặc > 2.000.000đ, lấy cái thấp hơn → phải biểu quyết trước khi chi.
  - Quỹ du lịch bật minh bạch sẵn; quỹ một lần mặc định tắt.
  - Chống chia nhỏ: các khoản cùng người nhận trong 24h cộng dồn khi so ngưỡng.
  - **Chi gấp:** chủ quỹ chi ngay được tối đa 1 khoản/ngày, kèm hóa đơn trong 24h; nhóm có 24h để phản đối. Quá bán phản đối → khoản đó thành **ứng trước của chủ quỹ** (quỹ không chịu).
  - Rút tiền về ví chủ quỹ cũng tính là khoản chi.

**Biểu quyết:**

| Mục | Quy tắc |
|---|---|
| Ai được bầu | Thành viên MoMo đã góp ít nhất một phần (kể cả trả bằng Ví Trả Sau), **hoặc đã xin góp muộn** (bấm "Tôi cần thêm thời gian": chia đợt / lùi hạn) — quyết định 02/12. **Riêng vote kế hoạch và điểm đến** (trước khi có ai góp): mọi thành viên còn trong quỹ. Người được tặng không bầu |
| Hạn | 24h ⚙; khi đang đi có thể chọn 1h |
| Khi nào tổng kết | **Không đóng sớm** (quyết định 02/12, áp dụng mọi loại biểu quyết): chờ **mọi người có quyền bầu đã bầu**, hoặc hết hạn. Lý do: phiếu khóa khi mình chưa kịp bầu gây ức chế |
| **Cách tổng kết** (đủ người hoặc hết hạn) | **Không ai phản đối → coi như đồng ý.** Có phản đối → theo đa số phiếu đã bỏ; hòa → chủ quỹ quyết (cùng cách xử lý hòa ở §7.4). Vote chọn phương án: nhiều phiếu nhất thắng, hòa → chủ quỹ quyết |
| Người đề xuất | Được bầu như mọi người |

### 6.6 Báo cáo
- Gửi khi tất toán, cuối mỗi tháng (quỹ nhiều kỳ), hoặc khi có người hỏi.
- Gồm: thu theo nguồn (ví / QR / tiền mặt đã xác nhận); từng khoản chi kèm hóa đơn và kết quả biểu quyết; tiền lãi nếu có; số dư; đã góp, đã tiêu và số dư của từng người; danh sách "không hóa đơn", "điều chỉnh".
- Agent viết 2–3 câu tóm tắt. **Mọi con số do hệ thống tính.** Agent không viết số nào không có trong dữ liệu.

### 6.7 Tất toán
- **Khi nào:** chủ quỹ bấm; hoặc agent gợi ý khi quá hạn 7 ngày mà quỹ không có hoạt động.
- **Bước 1, xác nhận:** mỗi người xem bảng của mình (đã góp, đã tiêu, số dư) và bấm **"OK"** hoặc **"Sai chỗ này"** (chỉ ra khoản nào). Có "Sai chỗ này" → agent sửa hoặc chuyển cho chủ quỹ, rồi gửi lại bảng cho những người bị ảnh hưởng. Đủ xác nhận (§13) → bước 2.
- **Bước 2, trả:** (1) hoàn tín dụng thành viên (dư, trùng, ứng trước); (2) hoàn số dư dương về ví; (3) nhắn riêng người có số dư âm, cho chọn **góp ngay** hoặc **trừ vào quỹ chuyến sau**.
- **Tiền dư chung** (quỹ một lần, mặc định theo tỷ lệ đã góp): hoàn theo tỷ lệ / chia đều / chuyển sang quỹ sau (ai không đồng ý thì rút phần mình trong 48h) / giữ lại (gia đình, sinh nhật).
- **Tiền lãi** chia theo cùng quy tắc với tiền dư; báo cáo hiện tiền lãi sau thuế (MoMo ghi thuế 4% trên tiền lời **[KĐ: 08/01/2025]**).
- Làm tròn xuống 1.000đ; phần lẻ cộng vào phần của chủ quỹ, ghi rõ trong báo cáo.
- **Agent không bao giờ chuyển tiền khi chưa có xác nhận.**

**Ví dụ quỹ cưới.** 10 người, mỗi người 500k, Minh là người được tặng → 9 người góp, mục tiêu 4.500.000đ.
- 6 người góp đúng qua QR. Hà góp 300k (thiếu 200k). Tú góp 500k hai lần (trùng 500k). Khang chưa góp.
- Hà được nhắc "còn 200k". Khang được nhắc riêng. Tú chọn hoàn → hoàn 500k. Chủ quỹ ghi Khang đưa 500k tiền mặt; Khang bấm xác nhận → mới tính.
- Quỹ minh bạch bật. Quà 4.200.000đ > ngưỡng (30% của 4.300.000 = 1.290.000) → biểu quyết → cả 9 người bầu xong, 7 đồng ý, 2 không → thông qua → chi.
- Hà góp nốt 200k. Thu 4.500.000, chi 4.200.000, dư 300.000 → mỗi người 33.333đ → làm tròn 33.000đ, phần lẻ 3.000đ vào phần của chủ quỹ.

---

## 7. P0: Quỹ đi du lịch, trọn hành trình

### 7.1 Các pha

| Pha | Bắt đầu | Kết thúc |
|---|---|---|
| **Lên kèo** | Một câu: "Nhóm 5 người đi Đà Lạt 3 ngày 2 đêm, budget 3tr/người, đi tháng 3" | Agent có đủ: điểm đến (hoặc cần gợi ý), số người, số ngày, budget, tháng đi |
| **Kế hoạch và dự toán** | | Cả nhóm vote xong kế hoạch |
| **Lập quỹ** | Kế hoạch đã chốt | Quỹ, QR, mức góp, lịch góp, cách chia bill, giao kèo (nếu bật) đã tạo |
| **Tích lũy** | Kỳ góp đầu | Hạn chốt tiền |
| **Mua dịch vụ** | Quỹ đủ tiền cho một hạng mục (chạy song song với tích lũy) | Đã mua các hạng mục cần đặt trước |
| **Trước chuyến** | Hạn chốt tiền (14 ngày ⚙ trước ngày đi) | Ngày đi |
| **Đang đi** | Ngày đi | Ngày về |
| **Tất toán** | Ngày về | Mọi người xác nhận, đã hoàn/thu, đã gửi báo cáo |

### 7.2 Tích lũy
- **Mức góp tháng** = dự toán ÷ số người ÷ số tháng tới hạn chốt, làm tròn lên 10.000đ (§7.4).
- **Ngày góp** ⚙: ngày 5 hằng tháng. Nhắc riêng trước 2 ngày, đúng ngày, quá 3 ngày (tối đa 3 lần/kỳ).
- **Sinh lời:** bật Túi Thần Tài cho quỹ du lịch (lãi suất theo app; bài 09/07/2025 ghi 4%/năm **[KĐ]**).
- **Báo tiến độ:** số đã tích dưới 80% ⚙ số lẽ ra phải có → báo nhóm "quỹ đang chậm X so với kế hoạch" (không nêu tên), nhắc riêng người còn nợ.
- **Bản đồ hành trình:** tiến độ hiện thành chiếc xe đi từ nơi xuất phát tới điểm đến. Vị trí xe = số đã tích ÷ dự toán. Tới kỳ mà còn người chưa góp thì xe "đang chờ ở trạm dừng", **không nêu tên ai**. Chia sẻ được thành ảnh ra Zalo / Messenger.
- **Cảnh báo trần:** dự toán > trần mỗi quỹ (D8) → báo ngay khi lập quỹ, đề xuất mua dịch vụ dần.
- **Vào muộn:** góp bù các kỳ đã qua, một lần hoặc chia vào các kỳ còn lại.
- **Rút trước chuyến:** theo giao kèo (§7.3). Không bật giao kèo thì: hoàn số đã góp, trừ phần của họ trong các khoản đã mua không hoàn lại được.

### 7.3 Giao kèo (D9)
- **Khi nào:** lúc lập quỹ, agent hỏi có bật giao kèo không. Bật thì agent điền giao kèo ngắn từ thông tin quỹ, **mỗi thành viên bấm đồng ý**. Người chưa đồng ý vẫn góp được, có nhãn "chưa vào kèo" chỉ chủ quỹ thấy.
- **Nội dung (điền từ thông tin quỹ, agent không tự nghĩ ra):** mức góp và ngày góp; hạn chốt tiền; ngày đi; luật rút; luật trễ góp; cách sửa giao kèo.
- **Luật rút:**

| Thời điểm rút | Được hoàn |
|---|---|
| Trước khi quỹ mua bất kỳ dịch vụ nào | 100% số đã góp |
| Sau khi quỹ đã mua dịch vụ | Số đã góp − phần của người đó trong các khoản **không hoàn lại được** |
| Có người thay vào (nhóm đồng ý) | 100%, người thay góp bù đúng phần đó |

  Không có tiền phạt ngoài thiệt hại thật. Phần mất của người rút ở lại quỹ cho những người còn lại.
- **Trễ góp:** trễ 1 kỳ → nhắc riêng như thường. Trễ 2 kỳ liên tiếp → agent hỏi riêng "bạn còn đi không?", kèm lựa chọn chia đợt / lùi hạn (§8.3). Agent không tự đưa ai ra khỏi kèo.
- **Sửa giao kèo:** cần 2/3 ⚙ thành viên đã vào kèo đồng ý; luật mới chỉ áp cho sự việc sau khi sửa.
- **Có người muốn rút:** agent tính số được hoàn theo bảng trên, trình cho người rút và chủ quỹ; người rút bấm xác nhận số tiền; nhóm được báo "Lan đã rút khỏi chuyến" (không nêu lý do).
- **Chi tiết luật rút (quyết định 30/11):**
  - Rút được khi chuyến đi đang tích lũy hoặc trước chuyến. Chủ quỹ không rút.
  - Luồng: người rút bấm "Tôi không đi nữa" → xem số được hoàn, bấm xác nhận → chủ quỹ duyệt → quỹ hoàn **ngay** về ví người rút.
  - "Hoàn lại được" theo chính sách của từng vé, phòng (cờ trong danh mục), không theo loại. Vé tính theo suất (xe, máy bay, tham quan): hoàn được thì trả lại 1 suất, người rút không mất gì; không hoàn được (ví dụ vé máy bay giá rẻ) thì người rút mất 1 suất. Chỗ ở tính cho cả nhóm không rẻ đi khi bớt người, nên người rút mất phần chia của mình (tổng ÷ số người lúc mua).
  - Seed Đà Lạt: vé xe hoàn được; homestay và vé tham quan không.
  - Phần góp chưa đủ trả phần vé, phòng không hoàn được → chưa rút được, góp đủ rồi rút.
- **Sau khi có người rút (quyết định 30/11):** code tính lại dự toán theo số người mới. Mức góp cũ vẫn đủ → chỉ báo nhóm. Thiếu → **cả nhóm biểu quyết chọn cách bù** (hạn 24h, người đã góp được bầu):
  - (a) đổi sang chỗ ở rẻ hơn gần nhất trong danh mục (chỉ khi chỗ ở chưa mua và danh mục có);
  - (b) giữ kế hoạch, tăng mức góp các kỳ còn lại;
  - (c) giữ mức góp, phần thiếu xử lý lúc chốt tiền: chỉ có khi thiếu (a) hoặc (b).
  - Luật thắng: tổng kết khi mọi người có quyền bầu đã bầu hoặc hết hạn (không thắng sớm, quyết định 02/12); phương án nhiều phiếu nhất thắng; hòa hoặc không ai bầu thì chủ quỹ quyết. Không áp luật 2/3 của "sửa giao kèo", vì nhóm buộc phải chọn một cách để đủ tiền.
  - Chọn (a) hoặc (b) thì mức góp mới ghi vào giao kèo và áp cho các kỳ chưa mở.
- **Rút giữa chuyến (quyết định 30/11, chưa làm trong code):** người rút chỉ trả phần mình đã dùng.
  - Bill chi tại chỗ: chỉ chịu bill có mặt. Từ lúc rút, người rút mặc định không có mặt trong các bill sau (§7.6).
  - Chỗ ở, vé đã mua cho cả chuyến: theo chính sách hoàn của từng phòng, vé (cờ trong danh mục), như rút trước chuyến. Hoàn được thì người rút nhận lại phần nhà cung cấp hoàn (chỗ ở: phần chia của mình cho các đêm chưa ở; vé: 1 suất chưa đi). Không hoàn được thì người rút chịu đủ phần của mình.
  - Chưa quyết: hoàn ngay lúc rút hay đợi tất toán; người rút có phần góp không đủ thì xử lý thế nào.
- Chưa làm: người thay vào (hoàn 100%).

### 7.4 Lên kèo, kế hoạch và dự toán (D12)
- **Lên kèo bằng một câu.** Agent luôn trả **một thẻ xác nhận**: dòng "Mình hiểu: …" với những gì câu đã nói, và chỉ hỏi phần còn thiếu bằng nút hoặc ô nhập (điểm đến, số ngày, budget và budget cho ai, khi nào đi, ai đi). Không bắt gõ lại câu. Quỹ chỉ tạo khi người lên kèo bấm xác nhận. **Chưa có điểm đến** (hoặc điểm chưa có giá) → thẻ gợi ý tối đa 3 điểm có dự toán mỗi người ≤ budget +20%, gần budget nhất trước; người lên kèo chọn (chưa vote nhóm). Số ngày ghi khoảng ("1-2 ngày") → chọn bằng nút. (Quyết định 01/12.)
- **Kế hoạch:** lịch trình theo ngày, chỗ ở, điểm ăn chơi vừa budget, **ưu tiên dịch vụ đặt được trên MoMo** (vé xe, vé máy bay, phòng, vé khu vui chơi). Mỗi hạng mục có chi phí ước tính, ghi rõ **"ước tính"**, cộng **10% dự phòng** ⚙.
- **Vote kế hoạch:** ai muốn đổi thì nhắn ("bỏ canyoning, thêm BBQ"), agent tính lại dự toán; vote theo §6.5.
- **Dự toán thành quỹ:** mức góp = dự toán ÷ số người ÷ số tháng tới hạn chốt, làm tròn lên 10.000đ. Agent lập quỹ với mục tiêu, lịch góp, cách chia bill.

**Ví dụ dự toán** (kế hoạch mẫu khi AI tắt; 5 người, Đà Lạt 3 ngày 2 đêm, góp 3 tháng). Xe và chỗ ở là giá giả lập; vé từng điểm là giá tham khảo tra 01/12/2026 (`migrations/0015_dalat_attractions.sql`, có nguồn từng điểm):

| Hạng mục | Ước tính | Đặt trên MoMo |
|---|---|---|
| Vé xe giường nằm khứ hồi | 2.500.000 | Có |
| Homestay 2 đêm | 3.000.000 | Có |
| Ăn uống 3 ngày | 4.500.000 | Một phần (quét QR) |
| Vé tham quan: cáp treo Đồi Robin 100k, Dinh III 25k, Đường hầm điêu khắc 90k, Ga Đà Lạt 50k, Langbiang 50k (Quảng trường Lâm Viên miễn phí) = 315k × 5 người | 1.575.000 | Có |
| Dự phòng 10% | 1.157.500 | – |
| **Tổng** | **12.732.500** | |

Mức góp: 12.732.500 ÷ 5 người ÷ 3 tháng = 848.834đ → làm tròn lên **850.000đ/người/tháng**.

**Thẻ đề xuất khi lên kèo bằng chat (quyết định 02/12):** đủ thông tin thì agent không tự chốt một kế hoạch mà đưa thẻ cho người lên kèo chọn: phương tiện (xe / máy bay, giá khứ hồi mỗi người, thời gian; có nhãn "gợi ý" theo luật ≤ 10 giờ), chỗ ở 3 hạng và ăn uống 3 mức (giá mỗi người), danh sách địa điểm (giá vé, thời gian, khu vực). Phần vừa budget được tick sẵn: hạng ở/ăn cao nhất mà phần ở, ăn, đi còn ≤ 80% budget, rồi thêm điểm từ đắt tới rẻ khi còn vừa budget (gồm dự phòng 10%) và lịch còn chỗ. Phương tiện hiển thị **lịch chuyến như trang bán vé** (quyết định 02/12): chọn xe hoặc máy bay, rồi chọn một chuyến chiều đi (ngày đầu) và một chuyến chiều về (ngày cuối), mỗi chuyến có giờ đi → giờ đến, nhà xe / hãng, thời gian, giá một chiều mỗi người; chuyến rẻ nhất được chọn sẵn. Giá là **giả lập có căn cứ**: nhà xe / hãng và khung giá lấy từ nguồn, giờ chạy lấy từ nguồn khi có (vd Hạnh Cafe 7:30, 21:30), còn lại giả lập, ghi rõ trên thẻ (migration 0021). Hai chuyến đã chọn là hai hạng mục "đặt được trong ví": quỹ đủ tiền thì agent chuẩn bị đặt đúng chuyến đó, **chủ quỹ bấm xác nhận** (UC6). Tổng và thời gian tham quan cập nhật ngay khi tick; chọn quá số ngày thì chặn. Bấm "Lên kế hoạch" → kế hoạch đúng các mục đã tick, nhóm biểu quyết như cũ. Câu nói số người khác nhóm hoặc chưa rõ budget cho ai thì hỏi ngay trên thẻ.

**Đổi budget → 3 gói (quyết định 02/12):** khi kế hoạch còn chờ biểu quyết mà có người nhắn ngân sách mới (UC10), agent lập 3 gói thay cho một kế hoạch: **Tiết kiệm** (homestay, ăn bình dân, điểm rẻ hoặc miễn phí), **Cân bằng** (khách sạn 3 sao, ăn tầm trung, thêm 1 điểm "đinh" đắt nhất), **Xịn** (4–5 sao/resort, nhà hàng, ưu tiên điểm đắt). Giá chỗ ở và ăn uống theo hạng lấy từ kho (`price_tiers`, có nguồn). Gói đắt nhất mà không vượt budget gắn nhãn "vừa budget"; gói vượt ghi "vượt X/người" nhưng vẫn chọn được. **Nhóm bầu một vòng**: chọn 1 gói, gói thắng là kế hoạch (không bầu đồng ý / không nữa), hòa thì chủ quỹ quyết; phiếu dự phòng mở cùng lúc. Lên kèo lần đầu vẫn là một kế hoạch như cũ.

**Chọn chi tiết theo từng bước ở tab Kế hoạch (quyết định 03/12):** thẻ trong chat chỉ hỏi phần câu chưa rõ (ai đi, budget, số ngày, điểm đến, khi nào đi); đủ thì có nút **"Chọn chi tiết ›"** mở tab Kế hoạch. Ở đó chọn theo 5 bước, mỗi bước một màn, nút **Tiếp ›** và **‹** quay lại: 1 Vé đi lại (xe / tàu / máy bay, chuyến đi và về) → 2 Chỗ ở → 3 Ăn uống → 4 Địa điểm → 5 Xem lại + "Lên kế hoạch". Vé đi trước vì giờ tới và giờ về quyết định số điểm xếp được. Bước nào cũng hiện tạm tính và còn / vượt bao nhiêu so với budget. Bước Địa điểm báo ngay điểm nào không xếp vừa lịch theo giờ vé (cùng cách xếp với server) và chưa cho đi tiếp. Sang chat hỏi agent rồi quay lại thì lựa chọn vẫn giữ.

**Đổi kế hoạch bằng chat, cả nhóm bầu (quyết định 02/12):** khi nhóm đang vote kế hoạch, **ai trong nhóm cũng nhắn đổi được** (không còn ô chọn / nút bỏ trên màn kế hoạch). Nhắn đổi vé (vd "đổi vé xe giường nằm") thì agent **hỏi lại đổi sang gì** (máy bay / tàu / xe, chỉ loại điểm đến có) và đưa lịch chuyến đi / về để chọn; chọn xong bấm **"Mở phiếu cho cả nhóm"**. Nhắn thêm / bỏ hạng mục ("bỏ vé tham quan", "thêm BBQ 1,5tr") thì agent đưa thẻ xác nhận, bấm Xác nhận cũng là mở phiếu. Phần đổi được tính giá sẵn lúc mở phiếu; phiếu như mọi biểu quyết (mọi thành viên bầu, không đóng sớm, đa số phiếu đã bầu, hòa thì chủ quỹ quyết). **Qua** → áp đúng phần đổi, lịch trình xếp lại theo giờ vé mới, tính lại dự toán (giữ mức dự phòng) và mức góp, xóa phiếu kế hoạch cũ để cả nhóm vote lại. **Không qua** → giữ nguyên. Kế hoạch đã khác lúc mở phiếu (đã lập quỹ, vé đã mua) thì không áp, agent báo nhắn lại. Đổi điểm đến / số ngày / budget / thời gian vẫn là việc của chủ quỹ (§5). Tàu hỏa có lịch chuyến thật (giờ, giá theo nguồn, migration 0023) cho Nha Trang, Đà Nẵng, Sa Pa (ga Lào Cai).

**Đi từ đâu (quyết định 03/12):** nơi xuất phát là thông tin bắt buộc khi lên kèo, như điểm đến và budget. Agent đọc trong câu ("mình ở Hà Nội muốn đi Đà Nẵng", "HN", "Sài Gòn", "từ Đà Nẵng"); câu không nói thì thẻ hỏi "Bạn đi từ đâu?" với các nơi có lịch chuyến (không tự lấy TP.HCM nữa); nói nơi chưa có chuyến thì báo và cho chọn nơi gần nhất. Điểm đến trùng nơi xuất phát thì chặn. Lịch chuyến có nguồn (migration 0028): từ **TP.HCM** (như cũ), từ **Hà Nội** (Đà Nẵng, Đà Lạt, Nha Trang, Phú Quốc, Sa Pa) và từ **Đà Nẵng** (Hà Nội, Nha Trang, Đà Lạt, Phú Quốc); tàu đúng giờ và giá trên trang nguồn, máy bay / xe giá theo nguồn, giờ giả lập khi nguồn không ghi. Tuyến chưa có chuyến thẳng (Hà Nội → Vũng Tàu, Đà Nẵng → Sa Pa / Vũng Tàu) thì bước Vé báo chưa có. Cả nhóm cùng một nơi xuất phát.

**Góp theo tháng hay góp 1 lần (quyết định 03/12):** đi xa thì góp theo tháng như cũ (ngày 5, tới hạn chốt 14 ngày trước ngày đi). Đi gần (cuối tuần này, 1–2 tuần nữa: thẻ lên kèo có lựa chọn này, agent hiểu "cuối tuần đi") mà không còn ngày góp tháng nào trước hạn chốt thì **góp 1 lần**: hạn trong 3 ngày từ khi lập quỹ, trễ nhất 1 ngày trước ngày đi; hạn chốt tiền là hạn đó. Đi trong vòng 1 ngày thì không kịp góp, agent báo chọn ngày xa hơn. Tin nhắn, giao kèo, màn kế hoạch ghi "góp 1 lần X" thay cho "X/tháng".

**Mức dự phòng do nhóm chọn (quyết định 02/12):** cùng lúc với phiếu kế hoạch, mở phiếu chọn phương án 5% / 10% / 20%; người lên kèo (chủ quỹ) được thêm một mức tự điền 0–30% làm phương án thứ tư. Mỗi phương án ghi dự toán và mức góp mỗi người. Kế hoạch tạm tính 10% (như bảng trên). Đủ người bầu hoặc hết hạn: mức nhiều phiếu nhất thắng, hòa thì chủ quỹ quyết; mức thắng tính lại dòng dự phòng, tổng và mức góp. **Quỹ chỉ lập khi phiếu kế hoạch đã thông qua và đã có mức dự phòng.** Ai được bầu: như phiếu kế hoạch (mọi thành viên còn trong quỹ).

**Lịch trình (quyết định 01/12):** mỗi ngày gồm các điểm tham quan cụ thể có giờ, giá vé và thời gian gợi ý. AI chọn điểm và thứ tự (không thấy giá); code xếp giờ: ngày đầu từ 13:00, các ngày khác từ 8:00, 30 phút di chuyển giữa hai điểm, nghỉ trưa 11:30–13:00 (điểm kéo quá 12:00 thì dời sang 13:00). Dự toán cộng vé từng điểm × số người; điểm miễn phí không có dòng dự toán. Giao diện ghi "giá tham khảo".

**Kho điểm đến và agent Tra cứu (quyết định 01/12):**
- Kho giá dùng chung cho mọi phiên. Điểm đến đã có trong kho thì lên kèo ngay, không gọi web.
- **Dữ liệu có sẵn (quyết định 02/12, migration 0018):** Đà Lạt, Đà Nẵng (kèm Hội An), Nha Trang, Phú Quốc, Hà Nội, Sa Pa, Vũng Tàu: điểm tham quan nổi tiếng (có cả điểm miễn phí như Chùa Linh Ứng), xe và/hoặc máy bay khứ hồi từ TP.HCM, chỗ ở và ăn uống theo người theo ngày. Mỗi dòng ghi link nguồn và ngày trang; nguồn lệch nhau thì ghi cả hai.
- **Đi xe hay bay (quyết định 02/12):** agent gợi ý theo quãng đường: xe khi đi xe một chiều ≤ 10 giờ, xa hơn hoặc ra đảo thì máy bay. Người lên kèo đổi được bằng lời ("đi máy bay", "đổi sang đi xe") hoặc trên thẻ xác nhận; dự toán chỉ tính một dòng đi lại theo lựa chọn cuối.
- Điểm đến chưa có: agent Tra cứu (Claude Sonnet 5.5 + web search) tra ở nền khoảng 1–3 phút: 6–8 điểm tham quan (giá vé người lớn, thời gian, khu vực), chỗ ở, ăn uống, xe khách từ nơi xuất phát (không nói thì mặc định TP.HCM, ghi trên thẻ). Agent trả lời ngay "đang tra", xong thì hiện nút "Lên kế hoạch [điểm đến]" với thông tin đã nói.
- Giá AI tra được vào dự toán chỉ khi qua kiểm tra của code: con số phải có trên chính trang nguồn (code tự tải trang), và nằm trong khoảng hợp lý (vé 0–2tr, phòng 0,3–15tr/đêm, ăn 100k–1tr/ngày, xe một chiều 50k–2tr). Mỗi mục giá có tối đa 3 nguồn, lấy nguồn đầu tiên qua kiểm tra. Code quy đổi: vé xe một chiều × 2, giá phòng ÷ số người một phòng.
- Lưu kèm link nguồn và ngày tra; tra lại sau 30 ngày. Dữ liệu người nhập (Đà Lạt) không bao giờ bị ghi đè.
- AI tắt (`LLM_PROVIDER=none`) thì không tra cứu; điểm đến chưa có trong kho báo "chưa có dữ liệu giá".

### 7.5 Mua dịch vụ và trước chuyến (D13)
- **Mua dịch vụ (quyết định 30/11, chưa làm trong code):** chỉ mua các hạng mục trong kế hoạch đã được nhóm biểu quyết thông qua (lúc tạo và sau mỗi lần sửa). Vì vậy **chủ quỹ có quyền đặt, không cần biểu quyết từng khoản**, kể cả khoản vượt ngưỡng. Khoản chi ngoài kế hoạch vẫn theo ngưỡng §6.5.
  - **Mốc đặt:** chủ quỹ chọn lúc lập quỹ, ghi vào giao kèo (từng thành viên đồng ý khi vào kèo). Ba lựa chọn: (1) đặt từng hạng mục ngay khi quỹ đủ tiền; (2) đặt hết tại hạn chốt tiền (ngày đi − 14); (3) đặt hết N ngày trước khi đi, N từ 1 đến 14.
  - Tới mốc: agent báo chủ quỹ "đủ tiền đặt X" (thứ tự chỗ ở → đi lại → vui chơi), chủ quỹ bấm đặt. Mua xong, vé nằm trong quỹ để cả nhóm xem.
  - **Tab Kế hoạch như app thật (quyết định 02/12):** màn tổng quan ngắn (thẻ tóm tắt + phiếu đang chờ: kế hoạch, đổi kế hoạch, gói, dự phòng) và các mục bấm vào: Lịch trình ›, Vé đi lại ›, Dự toán ›, Cần đặt ›, Giao kèo ›; mỗi mục mở màn riêng có nút ‹ quay lại.
  - **Chọn món để mua (quyết định 02/12):** tab Kế hoạch có mục "Cần đặt" liệt kê các món đặt được trong ví (chỗ ở → đi lại → vé tham quan), món đã mua có dấu ✓. Chủ quỹ tick nhiều món, thấy tổng tiền và số quỹ còn thiếu, bấm "Mua bằng tiền quỹ" một lần, **không biểu quyết**. Chủ quỹ nhắn "mua vé" thì agent hiện cùng danh sách trong chat. Thành viên chỉ xem trạng thái. Cả lô mua trong một giao dịch: thiếu tiền hoặc có món không mua được thì không món nào bị trừ tiền.
  - Code hiện tại: danh sách "Cần đặt" theo luật mới; thẻ "đủ tiền đặt X" trong chat vẫn theo luật cũ (vượt ngưỡng thì cả nhóm biểu quyết); chưa có mốc đặt trong giao kèo.
- **Cần đặt sớm mà quỹ chưa đủ:** chủ quỹ ứng phần thiếu; phần ứng tính là **đã góp thêm** của chủ quỹ (tín dụng, hoàn khi tất toán).
- **Hạn chốt tiền (UC9):** ngày đi − 14 ngày, chuyến chuyển sang "trước chuyến". Số thiếu = dự toán − tiền đang có trong quỹ − tiền đã mua dịch vụ.
  - Thiếu = 0 → báo nhóm "quỹ đã đủ tiền theo dự toán".
  - Thiếu > 0 → báo nhóm **còn thiếu bao nhiêu** và đưa phương án để nhóm vote: (1) bù một lần, mỗi người bù số thiếu ÷ số người còn đi, làm tròn lên; (2) cắt bớt hạng mục **chưa mua** (agent liệt kê, rẻ trước).
  - Cả hai trường hợp: nhắn riêng từng người còn nợ kỳ góp (số còn nợ), không nêu tên trong nhóm.
  - Code hiện tại: mới báo phương án bằng tin nhắn, chưa mở vote chọn phương án.
- **Dư dự kiến:** giảm kỳ cuối, hoặc nâng kế hoạch; nhóm chọn.
- MVP: danh mục dịch vụ và giá **giả lập**; không đặt vé thật.

- **Nhắc giờ đi (quyết định 03/12):** chỉ nhắc lúc trễ là mất tiền, để chuyến đi không thành chạy deadline. Mỗi vé đi lại đã chọn (chiều đi, chiều về) có 2 tin vào nhóm: **20:00 tối hôm trước** ("Mai 02/03 đi: … chạy lúc 07:30 ở bến xe TP.HCM. Có mặt trước 06:30, nhớ mang CCCD.") và **30 phút trước giờ phải có mặt** (máy bay có mặt trước 2 giờ, xe / tàu trước 1 giờ). Tin thứ hai gửi cả trong giờ yên lặng vì trễ là mất vé. Hẹn khi quỹ chuyển sang tích lũy (vé đã chốt); vé bị hủy hoặc quỹ đóng thì không nhắc. Không nhắc từng hoạt động trong lịch trình.
- **Đổi điểm tham quan (quyết định 03/12):** ai trong nhóm cũng đổi được một điểm trong lịch trình, kể cả điểm miễn phí như Lăng Bác (không có dòng dự toán). Hai cách, cùng một thẻ: nhắn agent ("mọi người không thích lăng bác, đổi chỗ khác") hoặc bấm **"Đổi điểm này"** dưới điểm đó trong Lịch trình. Thẻ liệt kê các điểm chưa có trong lịch trình (ảnh, giá vé, thời gian, khu vực, link review); chọn xong bấm **"Mở phiếu cho cả nhóm"**. Phiếu qua: điểm mới vào đúng chỗ điểm cũ, lịch xếp lại theo giờ vé, dự toán bỏ vé điểm cũ / thêm vé điểm mới. Agent chỉ chọn sẵn điểm cũ khi tên điểm có từ trùng với câu nhắn; không chắc thì cho người nhắn chọn điểm muốn đổi, không đoán.
- **Màn Dự toán (quyết định 03/12):** thẻ tổng nổi bật (tổng, mỗi người, gồm dự phòng, đã mua), rồi mỗi nhóm (đi lại, chỗ ở, ăn uống, vui chơi) một thẻ có icon và tổng riêng; giờ chuyến tách dòng phụ; trạng thái từng món là viên màu (Đã mua / Đặt được trong ví / Ước tính). Thanh thành viên trên trang demo nằm cột trái ở màn hình lớn để hai máy được cao hơn.
- **Tin nhắn nhóm dạng thẻ (quyết định 03/12):** mỗi tin là một thẻ: nhãn loại tin với icon nét (Biểu quyết kế hoạch, Mức dự phòng, Khoản ứng, Nhắc giờ đi…) và giờ, một tiêu đề đậm, các con số chính thành dòng riêng (dự toán, mỗi người góp, vé đi / về có giờ và giá), trạng thái là viên màu ("Bạn đã chọn…", "Đang mở · hạn …"), phần giải thích dài thu gọn sau "Xem thêm". Thẻ chỉ tách nội dung tin server gửi, không thêm số.
- **Đổi sau khi đã lập quỹ (quyết định 03/12):** quỹ đang góp vẫn vuốt / nhắn đổi được (điểm, vé, hạng mục) tới trước ngày đi; vẫn mở phiếu cho cả nhóm. Qua phiếu: lịch trình và dự toán đổi; kỳ đã mở giữ số cũ, **các kỳ còn lại góp theo dự toán mới** = (phần mỗi người theo dự toán mới − phần các kỳ đã mở) ÷ số kỳ còn lại, làm tròn lên 10.000đ (điểm đắt hơn thì góp thêm, rẻ hơn thì bớt); giao kèo cập nhật. Không còn kỳ nào thì chênh lệch xử lý lúc tất toán. Món đã mua vé thì không đổi được.
- **Thông báo như điện thoại (quyết định 03/12):** tới giờ nhắc, mỗi máy trong trang demo trượt xuống một banner ("Thủ quỹ AI · bây giờ", "Nhắc giờ đi", nội dung), tự ẩn sau 8 giây, bấm vào thì mở tab Kế hoạch. Khung máy luôn dựng đúng cỡ điện thoại thật 390×844, màn hình thấp thì thu nhỏ cả máy cho vừa trang.
- **Ảnh và review điểm tham quan (quyết định 03/12):** như trang du lịch, mỗi điểm có ảnh (Wikimedia Commons, ghi tác giả, giấy phép, link trang ảnh), 1–2 câu giới thiệu từ Wikipedia tiếng Việt (ghi link) và nút **"Xem review trên Google Maps ›"** mở đúng điểm. Không lưu, không giả lập review hay số sao. Điểm chưa có ảnh tự do thì chỉ hiện nút review (migration 0025).

- **Vé của tôi + agent tự mua (quyết định 03/12):** quỹ đủ tiền mua hết các món đặt được còn lại → chủ quỹ nhận **một** thẻ "Mua tất cả vé" (cả nhóm thấy tin "chờ chủ quỹ xác nhận"). Xác nhận một lần là agent mua hết trong một giao dịch (thiếu tiền thì không món nào bị trừ) và xuất **vé điện tử riêng cho từng người** còn trong quỹ: chung mã đặt chỗ của món, ghế / giường / số vé riêng, ngày dùng, mã QR. Mỗi người xem ở tab Kế hoạch → **Vé của tôi**. Mã, ghế, QR là giả lập (ghi rõ trên màn). Chưa đủ tiền mua hết thì báo từng món như cũ.
- **Tự mua đúng hạn chốt (quyết định 03/12):** kế hoạch đã được nhóm thông qua coi như đã đồng ý mua. Tới hạn chốt tiền (14 ngày trước ngày đi; góp 1 lần thì đúng hạn góp), agent tự mua các món đặt được còn lại, không hỏi lại: vé đi lại → chỗ ở → vé tham quan, món nào quỹ còn đủ tiền thì mua, món không đủ thì báo trong tin chốt tiền. Trước hạn, quỹ đủ tiền sớm thì chủ quỹ vẫn có thẻ "Mua tất cả vé" để mua sớm.
- **Tự khiếu nại hoàn tiền (quyết định 03/12):** món đã mua gặp sự cố (hủy chuyến, trễ hơn 3 giờ, điểm đóng cửa; demo giả lập trong Bảng điều khiển) → agent tự gửi khiếu nại tới nhà cung cấp (mã KN-…), báo nhóm số tiền đề nghị hoàn. Nhà cung cấp giả lập trả lời sau 2 giờ: hoàn 100% giá đã trả **về quỹ**, vé của mọi người chuyển "Đã hoàn tiền", món bị bỏ khỏi kế hoạch; agent gợi ý chủ quỹ đặt lại. Mỗi món chỉ một khiếu nại.
- **Mua theo dòng thời gian chuyến (quyết định 03/12):** chuyến đã bắt đầu (giai đoạn đang đi / tất toán / đóng) hoặc đã qua giờ chạy chiều đi → vé chiều đi không mua được nữa; vé chiều về chỉ mua được trước giờ chạy của nó. Thẻ mua của vé đó tắt nút ("Không còn đặt được" + lý do) và không còn là việc chờ của chủ quỹ; đặt tay báo lỗi 409; "Mua tất cả vé" và tự mua lúc chốt bỏ qua món đó; phiếu mua đã qua thì agent báo lý do chưa mua được. Chỗ ở, vé tham quan không bị chặn theo giờ.
- **Góp đủ mới được bắt đầu chuyến (quyết định 03/12):** chủ quỹ chỉ bấm "Bắt đầu chuyến" được khi (1) không thành viên nào còn nợ kỳ góp đã mở (kể cả chia đợt, lùi hạn) và (2) tổng tiền cả nhóm đã góp đủ dự toán (các kỳ chưa tới hạn cũng phải góp xong). Chưa đủ thì báo rõ ai còn thiếu bao nhiêu, hoặc quỹ còn thiếu bao nhiêu so với dự toán. So bằng tổng đã góp, không bằng số dư, nên bill đã chi từ quỹ trước ngày đi không làm thành thiếu. Tiền chuyển khoản không mã phải gán cho người góp trước.
- **Xác nhận bill (quyết định 03/12):** ai trả (quỹ hay tiền túi) thì gửi bill; mọi người có tên trong bill (trừ người gửi) nhận tin riêng có 3 nút: **Đúng** / **Tôi không dùng** (bỏ phần của mình, chia lại cho người còn lại) / **Bill sai** (ghi lý do, mở phiếu cả nhóm: giữ bill như cũ / bỏ phần người báo sai / người gửi tự chịu; hòa thì chủ quỹ quyết). 6 giờ chưa bấm thì agent hỏi lại riêng; 12 giờ chưa bấm coi như đồng ý. Bill chỉ tính vào số dư khi đã chốt (mọi người đã bấm hoặc quá 12 giờ, và phiếu "bill sai" đã đóng); bill đang chờ hiện ở tab Tất toán và chặn tất toán. Bill cũ, vé agent tự mua, quẹt chung không cần xác nhận (migration 0031).
- **Đi và về khác phương tiện (quyết định 03/12):** chiều đi và chiều về chọn loại riêng (vd. bay đi, tàu về), ở màn lên kế hoạch và thẻ đổi vé trong chat.
- **Mức dự phòng hòa phiếu (quyết định 03/12):** chủ quỹ thấy một việc "Chọn mức dự phòng" với mỗi mức một nút (kèm số mỗi người góp/tháng), chọn xong thì bấm lập quỹ; màn Quỹ / Quản lý nói rõ quỹ chưa lập vì đang chờ gì, không còn ghi "Mọi người đã góp đủ" khi chưa ai có khoản phải góp.

### 7.6 Đang đi
- **Lịch trình và vé đã mua** nằm trong quỹ.
- Chi từ quỹ theo §6.5, biểu quyết nhanh 1h.
- **Quẹt chung từ quỹ (D10):** chỉ khi đang đi và Quỹ minh bạch bật; chủ quỹ bật cho từng thành viên; chỉ trả cho điểm bán qua QR; **hạn mức mỗi người mỗi ngày** ⚙ (mặc định = ngân sách sống), vượt thì cần một thành viên khác duyệt; mỗi giao dịch hiện ngay trong nhóm; giao dịch MoMo là biên nhận.
- **Ngân sách sống:** mỗi sáng agent báo "hôm nay mỗi người còn tiêu được X". X = (dự toán còn lại của các hạng mục chi tại chỗ ÷ số ngày còn lại) ÷ số người, làm tròn xuống 10.000đ.
- **Chụp bill (D11):** cả nhóm chỉ cần chụp bill gửi vào quỹ. Agent đọc từng món, rồi:
  - **Chế độ "Chia đều":** chia đều tổng bill cho người có mặt.
  - **Chế độ "Theo món":** món chung (lẩu, bia, homestay) chia cho người có mặt; món riêng (ly cà phê) tính cho người gọi; món không ai nhận thì chia đều cho người có mặt.
  - **Người có mặt** mặc định là cả nhóm. Ngoại lệ nhắn vào nhóm ("t không uống bia", "trưa nay C không đi") → agent điều chỉnh bill tương ứng và hiện lại để người đó thấy.
  - **Hỏi lại khi không chắc:** bill có 2 bún bò mà chỉ một người nhận → agent hỏi lại trong nhóm, không tự đoán.
  - **Phần phụ:** VAT, phí phục vụ, giảm giá phân bổ theo tỷ lệ tiền món của mỗi người, nên tổng luôn khớp bill.
  - **Tổng khớp:** tổng các món đọc được phải khớp tổng bill (lệch ≤ 1.000đ) mới chốt; không khớp hoặc bill viết tay đọc kém → agent hiện các món đọc được để sửa tay.
- **Ghi đúng người trả:** bill trả bằng tiền quỹ tự khớp với giao dịch MoMo. Ai ứng tiền túi trả hộ thì khoản đó cộng vào phần đã góp của người đó. Khoản ứng trên ngưỡng → nhóm có 24h để phản đối.
- **Phát hiện trùng:** hai người gửi cùng một bill (cùng nơi bán, số tiền, thời gian gần nhau) → agent hỏi lại.
- **Cảnh báo:** chi thực tế đạt 80% ⚙ dự toán → báo nhóm; một hạng mục vượt dự toán → báo, kèm hạng mục còn dư.
- Hết tiền giữa chuyến → mở kỳ góp gấp.

### 7.7 Tất toán chuyến đi
Với mỗi thành viên:
- **Đã góp** = góp vào quỹ + đã ứng (tiền túi trả hộ, chủ quỹ ứng mua dịch vụ).
- **Đã tiêu** = tổng phần chịu trong các khoản chi (theo chế độ chia và ngoại lệ ở §7.6).
- **Số dư** = Đã góp − Đã tiêu. Dương: được hoàn. Âm: còn thiếu.
- **Bất biến:** tổng số dư cả nhóm = số tiền quỹ còn lại (chưa tính lãi).

Sau đó theo §6.7: mọi người bấm OK / Sai chỗ này → hoàn số dư dương về ví → nhắn riêng người còn thiếu (góp ngay hoặc trừ vào quỹ chuyến sau). Tiền dư có thể chuyển sang quỹ chuyến sau.

**Ví dụ 1, chế độ "Theo món"** (4 người; D đang chia đợt nên mới góp 1,5tr):

| Khoản chi | Ai chịu | A | B | C | D |
|---|---|---|---|---|---|
| Homestay 6tr | Cả 4 | 1,5tr | 1,5tr | 1,5tr | 1,5tr |
| Lẩu 1,2tr | Cả 4 | 300k | 300k | 300k | 300k |
| Bia 400k | A, B | 200k | 200k | – | – |
| **Đã tiêu** | | 2,0tr | 2,0tr | 1,8tr | 1,8tr |
| **Đã góp** | | 3tr | 3tr | 3tr | 1,5tr |
| **Số dư** | | +1,0tr | +1,0tr | +1,2tr | −300k |

Quỹ: thu 10,5tr − chi 7,6tr = 2,9tr, khớp tổng số dư (1,0 + 1,0 + 1,2 − 0,3). Agent hoàn cho A, B, C và nhắn riêng D về 300k còn thiếu.

**Ví dụ 2, có ứng trước** (5 người; mỗi người góp 4,8tr; quỹ 24tr; quỹ trả 21tr cho cả 5; An ứng taxi 1tr cho cả 5; Bình ứng lặn biển 1,5tr cho An, Bình, Chi):

| | Đã góp | Đã tiêu | Số dư | Kết quả |
|---|---|---|---|---|
| An | 5.800.000 | 4.900.000 | +900.000 | Nhận 900k |
| Bình | 6.300.000 | 4.900.000 | +1.400.000 | Nhận 1,4tr |
| Chi | 4.800.000 | 4.900.000 | −100.000 | Thiếu 100k |
| Dũng | 4.800.000 | 4.400.000 | +400.000 | Nhận 400k |
| Én | 4.800.000 | 4.400.000 | +400.000 | Nhận 400k |
| **Tổng** | 26.500.000 | 23.500.000 | **+3.000.000** | = quỹ còn 24 − 21 = 3tr ✓ |

**Tất toán giữa chuyến và góp thêm (quyết định 03/12):** tab Tất toán mở từ khi quỹ lập, không chờ kết thúc chuyến. Giữa chuyến là **số dư tạm tính** theo các bill đã gửi (cùng công thức ở trên). Đầu màn là một thẻ lớn ghi rõ: "Bạn sẽ **nhận lại X** từ quỹ" (hoàn về ví khi tất toán) hoặc "Bạn cần **góp thêm Y** vào quỹ" kèm nút **"Góp thêm Y ngay"** (trả bằng ví, bấm được cả giữa chuyến; tính vào phần đã góp), rồi dòng "vì sao": góp vào quỹ + trả hộ − phần đã tiêu = số dư. Tiền dư / thiếu đi **qua quỹ** (ít lệnh chuyển nhất). Chủ quỹ thấy thêm bảng cả nhóm (ai nhận lại, ai góp thêm); thành viên chỉ thấy phần mình (D3). Hoàn tiền dư vẫn chỉ khi kết thúc chuyến và mọi người xác nhận (§6.7).

### 7.8 Báo cáo chuyến đi và Trip Wrapped
- **Báo cáo:** như §6.6, thêm: dự toán so với thực chi theo hạng mục; dịch vụ đã mua bằng quỹ; ai ứng bao nhiêu; bảng số dư.
- **Trip Wrapped:** thẻ tổng kết chia sẻ được: tổng chi, chi trung bình mỗi người mỗi ngày, khoản lớn nhất, hạng mục tốn nhất, số ngày tích lũy, tiền lãi quỹ, dự toán so với thực chi.
  - Mọi con số lấy từ báo cáo; agent chỉ viết câu dẫn.
  - Tiền lãi ghi đúng số thật, không thổi phồng.
  - Không đưa lên thẻ thông tin riêng: ai rút khỏi kèo, ai chia đợt, ai dùng Ví Trả Sau, ai còn thiếu.
  - Cuối thẻ có nút "Chuyến sau đi đâu?": chuyển tiền dư sang quỹ mới, giữ nguyên nhóm.

---

## 8. P1 (dùng chung lõi; dịp do agent suy từ câu tạo quỹ, không có nút riêng)

| Dịp | Khác biệt chính |
|---|---|
| Cưới, quà sếp | Góp một lần, có hạn; giọng vui (ví dụ §6.7) |
| Tang | Giọng tế nhị; mọi tin nhắn do chủ quỹ duyệt; nhắc 1 lần, không nhắc dồn (§6.4) |
| Sinh nhật nhóm | §8.2 |
| Gia đình | §8.1 |
| Lưu trữ hóa đơn | §8.4 |

### 8.1 Gia đình
- **Nối với tính năng MoMo đã có thay vì làm lại:** Chia sẻ hóa đơn điện nước (tối đa 10 người **[KĐ]**) và MoMo Nhà Mình (bố mẹ – con, có báo cáo chi tiêu, đang triển khai theo đợt **[KĐ]**).
- Phần agent thêm: **báo cáo thu chi tháng** (ai góp bao nhiêu, chi theo hạng mục, nếu khoản chi có gắn người dùng thì thêm "mỗi người dùng bao nhiêu") và **nhắc tiền điện nước** trước hạn.
- MVP: một màn hình báo cáo làm sẵn với dữ liệu tổng hợp.

### 8.2 Sinh nhật nhóm
- Quỹ xoay vòng cả năm; mỗi sinh nhật là một kỳ, mở trước 10 ngày ⚙.
- Người có sinh nhật miễn góp và **không thấy quỹ của mình**.
- Agent gợi ý quà theo ngân sách; người mua quà xoay vòng hoặc chủ quỹ chỉ định. Dư giữ lại cho lần sau.

### 8.3 Người đang kẹt tiền
- **Chỉ mở khi chính họ yêu cầu** (nhắn riêng "đang kẹt" hoặc bấm "Tôi cần thêm thời gian"). Agent không tự đoán ai khó khăn.
- **Lựa chọn, theo thứ tự (D4):** (1) **chia đợt** phần còn thiếu thành 2 hoặc 3 đợt (người đó chọn), cách nhau 7 ngày, không vượt hạn chốt; (2) **lùi hạn** 14 ngày, tối đa tới hạn chốt; (3) Ví Trả Sau, chỉ khi họ tự chọn, hiện rõ phí và kỳ trả. Dịp tang: chỉ (1) và (2).
- **Ai biết gì:** bảng công khai chỉ hiện **"đang hoàn thành phần góp"**, không hiện số tiền. Chủ quỹ thấy lựa chọn (chia đợt / lùi hạn), không thấy lý do, không biết ai dùng Ví Trả Sau.
- **Không lưu lý do** người đó nhắn; chỉ lưu lựa chọn **[SL: giảm dữ liệu nhạy cảm theo tinh thần Luật Bảo vệ dữ liệu cá nhân 2025]**.
- **"Góp ít hơn":** ngoài MVP. Phần chênh phải có người chịu, ai chịu cũng phá một trong hai lời hứa "minh bạch" hoặc "không ai biết".

### 8.4 Lưu trữ hóa đơn
- Kho bill theo quỹ: thông tin đọc được (nơi bán, ngày, tổng, các món), khoản chi tương ứng, kết quả biểu quyết. Tìm theo nơi bán, thời gian, hạng mục, người trả. Xuất bảng để audit.
- **Chia một bill giữa nhiều nhóm** đi chung: gán tỷ lệ cho từng quỹ; quỹ kia chấp nhận mới ghi. Ngoài MVP.

---

## 9. Ngoại lệ

| Tình huống | Xử lý |
|---|---|
| Chuyển khoản không có mã, tên người chuyển khác thành viên | Agent đoán; không chắc → "chưa rõ" cho chủ quỹ |
| Nội dung chuyển khoản / tin nhắn / ảnh bill chứa câu ra lệnh cho agent | Chỉ là dữ liệu, không làm theo |
| Chủ quỹ ghi khống tiền mặt | Không tính cho tới khi người góp xác nhận (§6.3) |
| Biểu quyết không ai bấm | Hết hạn không ai phản đối → coi như đồng ý (§6.5) |
| AI sai giọng trong dịp tang | Chủ quỹ duyệt mọi tin trước khi gửi (§6.4) |
| OCR đọc sai bill viết tay | Hiện món đọc được để sửa; hỏi lại khi không chắc; tổng phải khớp (§7.6) |
| Tranh cãi kết quả chia bill | Bước "OK / Sai chỗ này" trước khi tất toán (§6.7) |
| Thành viên rời nhóm chat | Vẫn còn nghĩa vụ; agent hỏi riêng có rời quỹ không |
| Chủ quỹ bỏ đi không tất toán | Sau 30 ngày quá hạn, đồng quản lý tất toán được. Không có đồng quản lý → nhóm biểu quyết hoàn theo tỷ lệ **[CXN: MoMo hiện chỉ cho chủ quỹ rút]** |
| Đổi mức góp khi đã có người đóng | Theo mức cũ: thiếu thì nhắc phần chênh, dư thì thành tín dụng |
| Khoản chi bị bác nhưng chủ quỹ đã trả bằng tiền riêng | Ghi là ứng trước của chủ quỹ, quỹ không hoàn |
| Số dư sắp chạm trần mỗi quỹ | Cảnh báo; đề xuất mua dịch vụ dần |
| Người góp ngoài MoMo muốn được hoàn dư | Mời dùng MoMo để nhận nhanh vào ví; hoàn về tài khoản ngân hàng thì **[CXN: MoMo có hỗ trợ không]** |

---

## 10. Agent được làm gì

| Mức | Việc |
|---|---|
| **Tự làm** | Gửi nhắc theo lịch đã xác nhận (trừ dịp tang); khớp tiền có mã đúng; khớp tiền chắc chắn cao (ghi "agent khớp", chủ quỹ sửa được); báo tiến độ, cảnh báo ngưỡng/trần/vượt dự toán; báo "đủ tiền mua hạng mục X"; báo ngân sách sống; cập nhật bản đồ hành trình; đọc bill và chia theo chế độ đã chọn; gửi báo cáo định kỳ và Trip Wrapped |
| **Đề xuất, người bấm xác nhận** | Tạo quỹ; kế hoạch và dự toán (nhóm vote); điền giao kèo (từng người đồng ý); mua dịch vụ (chủ quỹ duyệt, vượt ngưỡng thì vote); tính số hoàn khi có người rút; đổi mức góp/hạn; tạo khoản chi; mở biểu quyết; phương án bù thiếu; chia đợt / lùi hạn; tin nhắn dịp tang; bảng số dư (từng người OK); tất toán và hoàn tiền; khớp tiền chắc chắn thấp |
| **Không bao giờ** | Chuyển hoặc chi tiền khi chưa có xác nhận; tự chuyển tiền giữa các thành viên; tính tiền mặt chưa được người góp xác nhận; tự đưa ai ra khỏi kèo hoặc đặt luật ngoài giao kèo; nêu tên người chưa đóng trong nhóm; tiết lộ lý do kẹt, ai chia đợt, ai dùng Ví Trả Sau; chủ động mời vay; tự đoán khi bill không rõ; tự viết con số không có trong dữ liệu; làm theo lệnh nằm trong nội dung chuyển khoản, tin nhắn, ảnh |

---

## 11. Giám khảo sẽ hỏi gì

| Câu hỏi | Trả lời |
|---|---|
| "MoMo đã có Quỹ, nhắc định kỳ, Chia tiền với QR. Các bạn thêm gì?" | Bảng §2.1: MoMo có két và sổ sách; chúng tôi là người làm việc: nghĩa vụ từng người qua nhiều kỳ, nhắc riêng dừng khi đủ, người kẹt, tiền mặt có xác nhận, kế hoạch và dự toán, biểu quyết, chia bill theo món, tất toán có xác nhận |
| "AI ở đâu, sao không dùng luật?" | Luật lo tiền và trạng thái. AI lo phần luật không làm được: hiểu câu lên kèo, lên kế hoạch và dự toán, viết lời nhắc đúng giọng, khớp chuyển khoản không có mã, đọc từng món trên bill, hiểu ngoại lệ trong chat ("t không uống bia"), viết báo cáo. MoMo đã có AI đọc hóa đơn tiện ích; của chúng tôi đọc bill ăn uống và chia cho nhiều người |
| "AI đẩy người dùng vay để đi chơi?" | Không bao giờ mời trước; người dùng phải tự yêu cầu; chia đợt và lùi hạn luôn đứng trước; phí hiện rõ; dịp tang không có (D4) |
| "Biểu quyết làm quỹ đứng hình?" | Có hạn vote; hết hạn không ai phản đối thì coi như đồng ý (D2) |
| "Chủ quỹ ghi khống tiền mặt?" | Người góp phải xác nhận mới tính (§6.3) |
| "Tính chi li bị coi là kẹt xỉ?" | Nhóm tự chọn "Chia đều" hoặc "Theo món"; không ai phải khai từng bữa (D11) |
| "Người ta chat trên Zalo, ai vào MoMo gõ?" | Khung chat của Quỹ chỉ dành cho việc tiền: bill, ngoại lệ, nhắc, biểu quyết, tất toán. Chuyện phiếm vẫn ở Zalo; agent gửi link / ảnh ra Zalo để kéo về. Không gõ thì bấm chọn món trên màn bill (§6.2) |
| "Chia bill sai thì sao?" | Tổng phải khớp bill; agent hỏi lại khi không chắc; mỗi người bấm OK / Sai chỗ này trước khi tất toán |
| "MoMo được gì?" | Người dùng mới từ người góp ngoài MoMo, số dư nằm lại, GMV du lịch trả từ quỹ, người dùng quay lại (§3.2) |
| "Giao kèo có phải phạt bạn bè?" | Không có tiền phạt; chỉ chịu đúng thiệt hại thật; có người thay thì không mất gì; nhóm tự bật (D9) |
| "Cho thành viên quẹt tiền quỹ, lỡ tiêu bậy?" | Chỉ điểm bán, hạn mức ngày, vượt thì người khác duyệt, hiện ngay cho cả nhóm, chỉ khi đang đi (D10) |
| "Hạn mức Quỹ thì sao?" | Tôn trọng trần, mua dịch vụ dần; nâng trần là đề xuất cho MoMo (D8) |
| "Số liệu nỗi đau ở đâu?" | Khảo sát của đội (V5). Không dùng số tự đoán |

---

## 12. Việc phải xác nhận trước demo

| # | Việc | Cách làm |
|---|---|---|
| V1 | Hạn mức hiện tại: số quỹ mỗi chủ quỹ, số thành viên, số dư tối đa | Mở app, xem điều khoản Quỹ |
| V2 | QR góp Quỹ có nội dung riêng từng người không; người ngoài MoMo góp được không | Thử trong app |
| V3 | Phí Ví Trả Sau hiện hành | Điều khoản trong app |
| V4 | Có được dùng tên "Quỹ MoMo" trong bài, hay phải gọi là ví mô phỏng | Hỏi BTC |
| V5 | Khảo sát 30–50 người về thu tiền nhóm, người kẹt tiền và bùng kèo du lịch | Google Form |
| V6 | Thành viên (không phải chủ quỹ) có thanh toán / quét VietQR bằng tiền quỹ được không | Thử bằng tài khoản thành viên |
| V7 | Đọc từng món trên bill thật (in máy, viết tay) đạt mức nào | Thử 10–20 bill thật; demo dùng bill in máy + dữ liệu bóc sẵn dự phòng |
| V8 | Chia tiền với QR ("Danh sách đã thu") còn dùng được không sau thông báo tạm ngừng 31/08/2025 | Mở mục Nhận tiền trong app |
| V9 | Hiện còn trả vé xe, vé máy bay, khách sạn bằng tiền quỹ được không; chủ quỹ hay cả thành viên | Đặt thử, xem bước chọn nguồn tiền |
| V10 | Quỹ MoMo hiện có khung chat / tin nhắn nhóm chưa (bot gửi thẳng vào Zalo không còn cần cho MVP) | Mở Quỹ trong app |

---

## 13. Mặc định đã điền, chưa được đội chốt

Các chỗ này không có trong góp ý của đội; đã điền tạm để quy tắc đầy đủ. Đội đổi thì sửa ở đây và ở mục tương ứng.

| Chỗ | Đang điền | Ở mục |
|---|---|---|
| Biểu quyết hết hạn mà có phản đối | Theo đa số phiếu đã bỏ; hòa → chủ quỹ quyết | §6.5 |
| "Đủ xác nhận" để tất toán | Tất cả bấm OK; hoặc hết 48h ⚙ mà không ai bấm "Sai chỗ này" thì coi như OK (cùng tinh thần biểu quyết hết hạn) | §6.7 |
| Nhắc xác nhận tiền mặt | Tối đa 2 lần | §6.3 |
| Hạn chốt tiền | 14 ngày trước ngày đi | §7.1 |
| Chia đợt, lùi hạn | 2 hoặc 3 đợt cách 7 ngày; lùi 14 ngày (quyết định 30/11) | §8.3 |
| Quỹ minh bạch | Bật sẵn cho quỹ du lịch (quyết định 30/11) | §6.5 |
| Thứ tự báo "đủ tiền đặt" | Chỗ ở → đi lại → vui chơi (quyết định 30/11) | §7.5 |

---

## 14. Nguồn

Đọc ngày 27–28/11/2026.

**MoMo Quỹ**
- [Trang Quỹ (FAQ, hạn mức 2 quỹ / 25 triệu)](https://www.momo.vn/quy-nhom)
- [Quyền lợi chủ quỹ và thành viên (hỏi đáp)](https://www.momo.vn/hoi-dap/quyen-loi-cua-chu-quy-va-thanh-vien-trong-quy-nhom-la-gi)
- [Đổi tên thành "Quỹ", lãi 4%/năm (09/07/2025)](https://www.momo.vn/tin-tuc/thong-bao/quy-nhom-nay-la-quy-dung-chung-dung-rieng-deu-tien-7641)
- [Quản lý tiền chung minh bạch (25/04/2025)](https://www.momo.vn/tin-tuc/thong-bao/quan-ly-tien-chung-tien-loi-minh-bach-voi-quy-7423)
- [Chuyển tiền bằng Quỹ (08/11/2024)](https://www.momo.vn/tin-tuc/thong-bao/tu-nay-ban-co-the-chuyen-tien-bang-quy-nhom-6878)
- [Quét VietQR bằng nguồn tiền Quỹ (14/01/2026)](https://www.momo.vn/tin-tuc/thong-bao/quet-vietqr-qr-ngan-hang-bang-nguon-tien-quy-de-8372)
- [Thanh toán vé bằng Quỹ Nhóm, khuyến mãi 17–28/04/2025](https://www.momo.vn/tin-tuc/khuyen-mai/thanh-toan-bang-quy-nhom-giam-ngay-10k-cho-mua-ve-7369)
- [Nâng cấp lên 10 quỹ, điều khoản sinh lời (08/01/2025)](https://www.momo.vn/tin-tuc/khuyen-mai/quy-nhom-momo-da-nang-cap-lam-chu-toi-10-quy-tich-7082)
- [Góp quỹ qua QR (11/12/2024)](https://www.momo.vn/tin-tuc/thong-bao/ra-mat-tinh-nang-gop-quy-nhom-qua-qr-nhan-tien-tu-7009)
- [Thưởng 20.000đ cho mỗi bạn mới (12/03/2025)](https://www.momo.vn/tin-tuc/thong-bao/thuong-khong-gioi-han-vao-quy-nhom-moi-ban-moi-7265)
- [Bản tin góp ý tháng 9, đề nghị đồng chủ quỹ (26/10/2026)](https://www.momo.vn/tin-tuc/thong-bao/ban-tin-gop-y-thang-9-kham-pha-nhung-tinh-nang-9100)
- [Phí Ví Trả Sau](https://www.momo.vn/blog/giai-dap-su-dung-vi-tra-sau-tren-momo-co-mat-phi-khong-c116dt1867), [Điều kiện Ví Trả Sau](https://www.momo.vn/blog/dieu-kien-mo-vi-tra-sau-la-gi-c116dt2575)

**MoMo, tính năng khác**
- [Chia tiền với QR (04/12/2024)](https://www.momo.vn/tin-tuc/thong-bao/ra-mat-tinh-nang-chia-tien-voi-qr-nhan-tu-moi-app-6952)
- [Chia tiền nhóm với QR, thông báo tạm ngừng từ 31/08/2025 (15/08/2025)](https://www.momo.vn/tin-tuc/thong-bao/chia-tien-nhom-sieu-nhanh-va-de-dang-voi-qr-tren-7811)
- [Mẫu QR nhắc trả (06/11/2024)](https://www.momo.vn/tin-tuc/thong-bao/nhac-tra-tien-kheo-hon-voi-mau-qr-nhan-tien-moi-6868)
- [Chia sẻ hóa đơn điện nước (26/02/2024)](https://www.momo.vn/tin-tuc/thong-bao/tinh-nang-moi-1-buoc-nhanh-gon-chia-se-hoa-don-5610)
- [Quản lý chi tiêu](https://www.momo.vn/quan-ly-chi-tieu)
- [MoMo Nhà Mình](https://www.momo.vn/momo-nha-minh), [đang triển khai theo đợt (19/05/2026)](https://www.momo.vn/tin-tuc/thong-bao/ban-tin-gop-y-va-tinh-nang-moi-thang-4-2026-8724)
- [AI nhập hóa đơn (24/12/2024)](https://www.momo.vn/tin-tuc/thong-bao/tinh-nang-ai-moi-nhap-hoa-don-nhanh-tien-chi-voi-7044)
- [Du lịch – Đi lại](https://momo.vn/du-lich-di-lai)
- [MoMo 15 năm, hơn 30 triệu người dùng](https://daibieunhandan.vn/momo-ky-niem-15-nam-nguoi-khong-lo-fintech-viet-nam-dat-30-trieu-nguoi-dung-cong-nghe-ai-lam-chu-loi-van-hanh-10397472.html) (chỉ thấy qua trích đoạn kết quả tìm kiếm, chưa mở bài **[SL]**)

**Đối thủ trong nước**
- [Techcombank TCB Friend Banking, điều khoản](https://techcombank.com/content/dam/techcombank/public-site/promo_file/tnc-friend-banking-techcombank-vie.pdf)
- [HDBank Quỹ nhóm](https://tapchitoaan.vn/them-tinh-nang-quy-nhom-app-hdbank-tiep-tuc-gia-tang-loi-ich-cua-he-sinh-thai-so10485.html)
- [Cake "Quỹ chung"](https://theleader.vn/cake-trao-quyen-tiep-can-tai-chinh-tu-som-cho-nguoi-tre-d42849.html)

**Quốc tế**
- [Cash App Pools (29/07/2025)](https://investors.block.xyz/investor-news/news-details/2025/Cash-App-Launches-Pools-for-Group-Payments/default.aspx)
- [Venmo Groups (14/11/2023)](https://newsroom.paypal-corp.com/2023-11-14-Introducing-Venmo-Groups)
- [PayPal ngừng Money Pools](https://newsroom.uk.paypal-corp.com/evolving-the-ways-you-can-collect-and-raise-money), [PayPal đưa pooling trở lại (11/2024)](https://techcrunch.com/2024/11/14/paypals-new-feature-will-let-you-easily-split-expenses-with-family-and-friends)
- [Splitwise trên App Store](https://apps.apple.com/us/app/splitwise/id458023433), [Đánh giá Splitwise](https://www.moneycrashers.com/splitwise-review/)
- [Tricount trên App Store](https://apps.apple.com/us/app/-/id349866256), [bunq mua Tricount](https://www.aol.com/news/bunq-acquire-group-expenses-app-193210714.html)

**Hành vi và thị trường**
- [Đòi nợ như ăn xin (VnExpress)](https://vnexpress.net/doi-no-nhu-an-xin-4615087.html), [Mất bạn vì cho vay tiền (VnExpress)](https://vnexpress.net/mat-ban-vi-cho-vay-tien-4824157.html)
- [Khảo sát Anh: 46% không đòi vì ngại](https://www.yahoo.com/now/one-in-four-brits-is-owed-money-by-a-friend-research-shows-092342822.html)
- [Xu hướng du lịch Gen Z Việt (Nhân Dân)](https://nhandan.vn/xu-huong-du-lich-cua-gen-z-viet-uu-tien-chuyen-di-ngan-ngay-giau-trai-nghiem-va-toi-uu-chi-phi-post957629.html)
- [Ví điện tử và áp lực vay tiêu dùng](https://thuonghieucongluan.com.vn/vi-dien-tu-tien-ich-tai-chinh-hay-ap-luc-tieu-dung-moi-a326241.html)

**Pháp lý**
- [Luật Bảo vệ dữ liệu cá nhân 2025](https://thuvienphapluat.vn/van-ban/Bo-may-hanh-chinh/Luat-Bao-ve-du-lieu-ca-nhan-2025-so-91-2025-QH15-625628.aspx), [Điểm mới từ 01/01/2026](https://vneconomy.vn/nhung-diem-moi-trong-luat-bao-ve-du-lieu-ca-nhan-tu-112026.htm)
