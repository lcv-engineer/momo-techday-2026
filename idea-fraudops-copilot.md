# GiveUs50M: Fraud-Ops Copilot

> Bản đổi hướng tiếp cận ngày 23/11/2026. Thay thế PHẦN 2 của [problem-statement.md](problem-statement.md) (hệ miễn dịch 8 agent hướng người dùng).
> **[Giả thuyết]** là nhận định chưa có số liệu, sẽ đo trong sandbox hoặc hỏi BTC.

---

## PROBLEM STATEMENT

### Vấn đề
Lừa đảo ở Việt Nam đã chuyển từ hack tài khoản sang thao túng con người để họ tự tay chuyển tiền. Mạo danh công an là kịch bản phổ biến nhất năm 2025; năm 2024 người Việt mất khoảng 18.900 tỷ đồng vì lừa đảo trực tuyến.

MoMo đã chấm điểm rủi ro từng giao dịch theo thời gian thực, và 99,5% người được cảnh báo đã dừng lại. Vậy cái còn thiếu không nằm ở **sức chặn**, mà ở **tốc độ học**:

- **Kẻ lừa xoay tài khoản nhận tiền nhanh hơn phòng thủ học được.** Một đường dây bán khoảng 3.000 tài khoản. Mỗi tài khoản mới là một "zero-day": nạn nhân đầu tiên của nó không được bảo vệ.
- **Từ báo cáo đầu tiên đến luật chặn là một chuỗi việc thủ công.** Đọc ảnh chat, bill, mã QR, ghi âm; ghép các báo cáo rời rạc thành một chiến dịch; viết luật; đoán xem luật có chặn nhầm người tốt không; xin duyệt. Mỗi bước nằm ở một người hoặc một hệ thống khác. **[Giả thuyết: mất vài giờ đến vài ngày. Sẽ hỏi BTC; nếu không có số liệu sẽ đo thời gian làm tay trong sandbox để làm mốc so sánh.]**
- **Luật bật nhanh thì sợ chặn nhầm, luật bật chậm thì thêm người mất tiền.** Chuyên viên phải chọn giữa hai rủi ro mà không có công cụ nào cho họ thấy trước hậu quả.
- **Dữ liệu đầu vào mỏng.** Chỉ 32% nạn nhân đi trình báo, nên phần lớn vụ lừa không bao giờ trở thành tín hiệu bảo vệ người kế tiếp.

### Target user
**Chuyên viên Fraud-Ops** của ví điện tử: người phải học kịch bản lừa mới và biến nó thành luật chặn trước khi nạn nhân tiếp theo chuyển tiền.
Người hưởng lợi cuối cùng: người chuyển tiền qua ví, đặc biệt nhóm hay bị nhắm tới (người lớn tuổi, sinh viên, người tìm việc).

### Một câu
> Lớp chặn tại bước chuyển tiền đã mạnh. Nút thắt còn lại là **khoảng cách từ báo cáo đầu tiên đến luật chặn được duyệt**: kẻ lừa đổi tài khoản trong vài phút, còn người học thì mất vài ngày.

---

## SOLUTION

### Cách tiếp cận mới

**Trước (đã bỏ):** agent hành động *thay người dùng* ở ba thời điểm (mồi nhử giữ chân kẻ lừa, hộ vệ hỏi người đang chuyển, cứu hộ dẫn nạn nhân). Cần người dùng chuyển cuộc chat ra khỏi Zalo/Facebook, cần quyền can thiệp vào luồng chuyển tiền, và nhiều agent dàn trải ở ba nhóm người dùng.

**Nay:** dồn toàn bộ vào một chỗ nghẽn duy nhất và biến nó thành **một đội Fraud-Ops thu gọn gồm các agent, chuyên viên là người chỉ huy**.

Ba thay đổi cốt lõi:
1. **Đầu vào là những gì MoMo đã có hoặc lấy được hợp pháp**: phản ánh giao dịch rủi ro của người dùng, ticket CSKH, ảnh/ghi âm đính kèm báo cáo, nguồn công khai (báo chí, trang cảnh báo lừa đảo). Không cần truy cập Zalo hay chặn chat của ai.
2. **Chặn theo "chữ ký chiến dịch", không chỉ theo từng tài khoản.** Chặn một tài khoản thì kẻ lừa dùng tài khoản khác trong số 3.000. Hệ thống rút ra *chữ ký* của cả đường dây (kịch bản, nội dung chuyển khoản, nhịp tiền vào, tuổi tài khoản, cách rút tiền) để bắt cả tài khoản anh em chưa có ai báo cáo. Đây là cách duy nhất bảo vệ được nạn nhân đầu tiên của tài khoản mới.
3. **Không luật nào lên mà chưa bị tấn công thử.** Trước khi trình chuyên viên, luật đã được ước lượng chặn nhầm trên lịch sử, bị phản biện, và bị red-team thử lách.

### Đội agent (cắm vào lớp sẵn có của MoMo, không thay thế)

| # | Agent | Làm gì | Đầu ra |
|---|---|---|---|
| 1 | **Điều Tra** | Đọc bằng chứng đa phương thức (ảnh chat, bill giả, mã QR, ghi âm) và chuẩn hóa thành thực thể | Hồ sơ vụ việc: STK, link, QR, tổ chức bị mạo danh, kịch bản, mốc thời gian |
| 2 | **Chiến Dịch** | Gom hồ sơ rời rạc vào đồ thị, nhận ra "vụ này cùng đường dây với vụ kia", rút chữ ký của cả đường dây | Hồ sơ chiến dịch + chữ ký + danh sách tài khoản nghi là anh em |
| 3 | **Thợ Luật** | Soạn luật ở hai tầng: tầng tài khoản (chặn/theo dõi) và tầng chữ ký (bắt tài khoản mới). Ánh xạ sang các mức cảnh báo Xanh/Vàng/Đỏ sẵn có | Luật dạng có cấu trúc, đọc được bằng mắt người |
| 4 | **Kiểm Thử** | Chạy luật trên lịch sử giao dịch (sandbox), ước lượng số giao dịch lừa bắt được và số giao dịch tốt bị chặn nhầm, thử ở chế độ "chạy bóng" | Báo cáo bắt/nhầm, danh sách giao dịch bị ảnh hưởng |
| 5 | **Phản Biện** | Tìm lý do bác luật: nhóm người dùng hợp lệ nào sẽ bị chặn (chuyển tiền cho người thân, cửa hàng nhỏ), luật có dễ bị lách không | Danh sách phản đối kèm bằng chứng, luật bị đề nghị siết hoặc nới |
| 6 | **Red-team** | Sinh biến thể kịch bản và hành vi tài khoản để thử lách luật trong sandbox; chạy trước khi trình duyệt và chạy nền liên tục | Tỷ lệ luật bị lách, lỗ hổng gửi ngược cho Thợ Luật |
| 7 | **Lời Cảnh Báo** | Viết lời cảnh báo khớp đúng kịch bản cho người chuyển tiền kế tiếp, nêu lý do cụ thể thay vì "giao dịch rủi ro" | Nội dung cảnh báo gắn với luật, đi qua giao diện cảnh báo sẵn có |

### Luồng làm việc

```
Báo cáo / ticket / ảnh / ghi âm / nguồn công khai
        │
        ▼
  Điều Tra ──► Chiến Dịch ──► Thợ Luật ──► Kiểm Thử ──► Phản Biện ──► Red-team
                                 ▲                                       │
                                 └───────── lỗ hổng, đề nghị sửa ────────┘
                                                   │
                                                   ▼
                          THẺ QUYẾT ĐỊNH cho chuyên viên (một màn hình)
                          Duyệt · Bác · Sửa · Chạy bóng trước
                                                   │
                                                   ▼
        Lớp phòng thủ sẵn có chặn người dùng kế tiếp, kèm Lời Cảnh Báo rõ lý do
                                                   │
                       kết quả (người dùng dừng lại hay vẫn chuyển) ──► quay về Chiến Dịch
```

**Thẻ quyết định** là điểm khác biệt về trải nghiệm: chuyên viên không đọc 5 báo cáo và 3 bảng tính. Họ thấy một thẻ gồm *chiến dịch này là gì, bằng chứng, luật đề xuất, chặn được bao nhiêu và nhầm bao nhiêu, người phản biện nói gì, red-team lách được bao nhiêu lần*, rồi bấm một trong bốn nút. Con người luôn quyết định cuối. Mọi quyết định được lưu để Phản Biện học dần khẩu vị của đội.

### Demo để giám khảo tự dùng thử

1. **Giám khảo vào vai chuyên viên.** Thả 3–5 bằng chứng vào hệ thống (mẫu có sẵn, hoặc ảnh chat tự dựng). Xem đội agent làm việc trực tiếp, chiến dịch hình thành trên đồ thị.
2. **Nhận thẻ quyết định**, thử bác hoặc sửa luật, xem ước lượng chặn nhầm đổi theo.
3. **Duyệt luật, rồi đổi sang vai người dùng.** Thử chuyển tiền vào một tài khoản **chưa từng được báo cáo nhưng cùng chữ ký**. Hệ thống chặn, kèm lời cảnh báo đúng kịch bản. Đây là khoảnh khắc "bảo vệ nạn nhân đầu tiên của tài khoản mới".
4. **Bảng điểm sandbox:** thời gian từ bằng chứng đến luật được duyệt (so với mốc làm tay), số tài khoản anh em bắt được, tỷ lệ chặn nhầm ước lượng, tỷ lệ luật bị red-team lách.

### Kết quả mong đợi (chỉ đo trong sandbox, ghi rõ là sandbox)
- Thời gian từ bằng chứng đầu tiên đến luật được duyệt: **vài phút**, thay vì làm tay.
- Một tài khoản mới cùng đường dây bị chặn **trước khi có người báo cáo**.
- Mọi luật đều có ước lượng chặn nhầm, qua phản biện và red-team trước khi tới tay chuyên viên.

### Phạm vi 11 ngày (nộp trước 23:59 ngày 03/12/2026)

| Ngày | Việc |
|---|---|
| 23–25/11 | Sổ cái giả lập + dữ liệu tổng hợp (kịch bản lừa ở Việt Nam, vài đường dây với tài khoản xoay vòng). Điều Tra + Chiến Dịch |
| 26–27/11 | Thợ Luật + Kiểm Thử. **Gửi câu hỏi BTC trước 23:59 ngày 27/11** (số liệu thời gian xử lý hiện tại, có dữ liệu mẫu không) |
| 28–29/11 | Phản Biện + thẻ quyết định + giao diện chuyên viên |
| 30/11 | Red-team chạy lô, vòng phản hồi về Thợ Luật |
| 01/12 | Vai người dùng (chặn + Lời Cảnh Báo), bảng điểm |
| 02/12 | Ổn định, tài khoản dùng thử, giới hạn tần suất LLM |
| 03/12 | Video 3 phút, slide 10 trang, hướng dẫn 1 trang A4, README, nộp bài |

Để ngỏ sau cuộc thi (không làm trong 11 ngày, chỉ nói trong slide): agent Cứu Hộ giúp nạn nhân dựng hồ sơ trình báo trong giờ vàng, vừa giúp nạn nhân vừa tăng lượng báo cáo cho Điều Tra; agent mồi nhử và diễn tập chống lừa cho nhóm dễ bị nhắm tới.

### Rủi ro và cách chặn
- **Trùng việc MoMo đã làm:** không làm lại chấm điểm giao dịch. Slide có một trang "MoMo đã có gì / chúng tôi thêm gì": MoMo có lớp chặn, chúng tôi rút ngắn đường từ bằng chứng đến luật.
- **Không có dữ liệu thật:** dùng dữ liệu tổng hợp, ghi rõ trong README (nguồn, phạm vi, công cụ AI đã dùng, theo thể lệ). Mọi con số chỉ là số sandbox.
- **Luật sai gây chặn nhầm:** con người duyệt cuối, có chế độ chạy bóng, có đường rút luật nhanh.
- **Red-team sinh kịch bản lừa:** chỉ chạy trong sandbox, không công khai, chỉ để phòng thủ.
- **Chi phí LLM:** hạn mức mỗi phiên, giới hạn tần suất.
