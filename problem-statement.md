# Problem Statement & Solution: Fraud-Ops Copilot chống lừa đảo thao túng tâm lý

> Bản sửa ngày 22/11/2026 dựa trên [evidence-problem-statement.md](evidence-problem-statement.md).
> Ký hiệu: **[E§n]** là evidence ở mục n của file evidence. **[Giả thuyết]** là nhận định chưa có số liệu, sẽ kiểm chứng bằng phỏng vấn hoặc sandbox.
> Chủ đề cuộc thi: **Chống lừa đảo** (chính), **Trợ lý AI**, **An ninh mạng**.

---

# PHẦN 1: PROBLEM STATEMENT

## 1.1 Bối cảnh

Lừa đảo trực tuyến ở Việt Nam đã chuyển từ chiếm đoạt tài khoản sang **thao túng con người để họ tự tay chuyển tiền**:
- Năm 2024 người Việt thiệt hại khoảng **18.900 tỷ đồng**; cứ 220 người dùng smartphone thì có 1 nạn nhân. Năm 2025 thiệt hại vẫn ở mức hàng nghìn tỷ đồng, ước tính từ 6.000 đến hơn 8.000 tỷ tùy nguồn. **[E§1]**
- **Mạo danh công an** là hình thức phổ biến nhất năm 2025. Các kịch bản "việc nhẹ lương cao" và đầu tư lợi nhuận cao vẫn rất phổ biến. **[E§1]**
- Sinh trắc học (QĐ 2345 từ 01/07/2024, TT 17/2024 từ 01/01/2025) đã giảm khoảng 50% số vụ lừa đảo. Nhưng **xác thực khuôn mặt vô nghĩa khi chính nạn nhân tự nguyện chuyển tiền**, và tài khoản trung gian vẫn bị mua bán, có đường dây dùng khuôn mặt AI để vượt xác thực. **[E§2]**
- Kẻ lừa đã dùng AI để sản xuất kịch bản hàng loạt. Kịch bản mới xuất hiện nhanh hơn tốc độ phòng thủ học được chúng. **[E§1]**

## 1.2 Hiện trạng phòng thủ (ghi nhận đúng những gì MoMo đã làm)

MoMo đã có một lớp phòng thủ mạnh **tại bước chuyển tiền**: hàng chục mô hình AI chấm điểm mỗi giao dịch trong 100–300 ms, Graph Network, cảnh báo tài khoản nhận tiền theo 3 mức Xanh/Vàng/Đỏ, phản ánh giao dịch rủi ro, phát hiện deepfake trong eKYC. MoMo tự công bố **99,5% người nhận cảnh báo đã dừng lại**. **[E§0]**

Bài toán của đội **không phải** làm lại lớp này. Bài toán là những gì lớp này, theo chính MoMo thừa nhận, **không nhìn thấy được**.

## 1.3 Ba khoảng trống

MoMo mô tả nền tảng tài chính **chỉ thấy "phút thứ 89"** của một vụ lừa. **[E§0]** Đội chia vòng đời vụ lừa thành ba khoảng trống:

```
 Phút 1 ─────────────── 88 │ 89–90 │ Sau phút 90 ────────────►
 Thao túng NGOÀI nền tảng   │ Chuyển│ Tiền đã mất, giờ vàng
 (gọi điện, Zalo, FB, Tele) │ tiền  │ để phong tỏa
      KHOẢNG TRỐNG A        │ MoMo  │    KHOẢNG TRỐNG B
                            │ mạnh  │
 ─── KHOẢNG TRỐNG C: Fraud-Ops học mẫu lừa mới quá chậm so với kẻ lừa ───
```

### Khoảng trống A: Phút 1–88, giai đoạn thao túng nằm ngoài tầm nhìn
- **Pain của người dùng:** nhận cuộc gọi hoặc tin nhắn đáng ngờ nhưng không có cách nhanh nào để biết đó có phải lừa không, và cũng không biết hỏi ai. Bằng chứng (chat, ảnh, QR, ghi âm) nằm ở app khác, tách rời ví.
- **Hệ quả cho hệ thống:** khi kẻ lừa dùng **tài khoản trung gian mới hoặc kịch bản mới**, mô hình tại bước chuyển tiền chưa có tín hiệu nào. Đây là các vụ "zero-day" lọt qua. **[E§2, E§3]**
- **Nhóm bị thao túng sâu:** một phần người dùng vẫn chuyển tiền dù đã được cảnh báo, vì kẻ lừa dặn trước cách bỏ qua cảnh báo và nói dối mục đích giao dịch. Hiện tượng này được ghi nhận ở Anh và Úc. **[E§3]** Nhóm này có thể chiếm phần thiệt hại lớn nhất. **[Giả thuyết]**
- **Cô lập:** kẻ mạo danh công an ép nạn nhân giữ bí mật, nên người thân không biết để can thiệp. **[Giả thuyết, sẽ kiểm chứng qua phỏng vấn]** Singapore đã phải cho cảnh sát quyền tạm ngăn nạn nhân tự chuyển tiền (07/2025), một dấu hiệu cho thấy cảnh báo thôi là không đủ. **[E§4]**

### Khoảng trống B: Sau phút 90, nạn nhân bơ vơ trong giờ vàng
- **Pain:** mất tiền rồi không biết làm gì trước. Ngân hàng chỉ tạm đóng băng hoặc tra soát được; muốn phong tỏa lâu dài phải có yêu cầu của công an. Hồ sơ gồm đơn, CCCD, sao kê, ảnh chat, STK nhận tiền, rất rối với người đang hoảng loạn. **[E§5]**
- **Giờ vàng ngắn:** cần báo trong vài giờ đầu, vì tiền có thể bị chuyển qua tài khoản trung gian chỉ trong 15 phút đến vài giờ. **[E§5]**
- **Phần lớn nạn nhân không trình báo:** chỉ **32,12%** báo cơ quan chức năng năm 2025, giảm từ 45,69% năm 2024. **[E§5]**
- **Bị lừa lần hai:** các dịch vụ "hỗ trợ lấy lại tiền", kể cả mạo danh Bộ Công an, tiếp tục lừa nạn nhân. **[E§5]**
- Không tìm thấy tính năng hỗ trợ sau khi mất tiền trên các kênh công khai của MoMo. **[E§0]**

### Khoảng trống C: Fraud-Ops học chậm hơn kẻ lừa
- **Dữ liệu mỏng:** khoảng 68% vụ không được báo thì không bao giờ trở thành tín hiệu bảo vệ người kế tiếp. Khoảng trống B trực tiếp làm nghèo dữ liệu của Fraud-Ops. **[E§5]**
- **Ghép thủ công:** nối các báo cáo phi cấu trúc thành ổ nhóm là việc tốn công. MoMo tự nói truy vết liên nền tảng mất nhiều thời gian, và mô hình liên minh phòng thủ chủ động vẫn ở dạng đề xuất. **[E§0, E§6]**
- **Luôn bị động:** chỉ học được kịch bản mới sau khi đã có người mất tiền, trong khi kẻ lừa sinh kịch bản bằng AI. **[E§1]**
- **Sợ chặn nhầm** khi bật luật nhanh, và thời gian từ báo cáo đầu tiên đến khi chặn được. **[Giả thuyết, đã hỏi BTC; nếu không có số liệu sẽ đo trong sandbox]**

## 1.4 Đối tượng
- **Người dùng cá nhân chuyển tiền**, ưu tiên nhóm hay bị nhắm tới: người lớn tuổi, sinh viên, người tìm việc.
- **Nạn nhân vừa mất tiền**, trong giờ vàng.
- **Chuyên viên Fraud-Ops của ví điện tử.**

## 1.5 Problem Statement (một câu)

> Lớp phòng thủ tại bước chuyển tiền đã chặn được đa số vụ lừa, nhưng nó chỉ thấy "phút thứ 89". **Giai đoạn thao túng xảy ra ngoài nền tảng, giờ vàng sau khi mất tiền, và tốc độ học mẫu lừa mới của Fraud-Ops** vẫn là ba khoảng trống. Ở đó nạn nhân bị bỏ lại một mình, và cứ hai phần ba vụ lừa thì không bao giờ trở thành dữ liệu để bảo vệ người tiếp theo.

## 1.6 Thành công trông như thế nào (đo trong sandbox, không công bố như số liệu thật)
- Thời gian từ bằng chứng đầu tiên đến khi có luật chặn được duyệt: **vài phút**.
- Một vụ lừa zero-day (tài khoản mới, kịch bản mới) bị chặn ở **người dùng thứ hai** chứ không phải người thứ hai mươi.
- Tài khoản mới cùng đường dây bị chặn **trước khi có người báo cáo**.
- Mọi luật chặn đều có ước lượng chặn nhầm, và **con người duyệt cuối**.

---

# PHẦN 2: SOLUTION: Fraud-Ops Copilot

> Đổi hướng ngày 23/11/2026: bỏ hệ 8 agent hướng người dùng, dồn vào **Khoảng trống C** (tốc độ học của Fraud-Ops). Bản đầy đủ theo định dạng nộp bài: [idea-fraudops-copilot.md](idea-fraudops-copilot.md).


## 2.1 Cách tiếp cận mới

**Trước (đã bỏ):** agent hành động *thay người dùng* ở ba thời điểm (mồi nhử giữ chân kẻ lừa, hộ vệ hỏi người đang chuyển, cứu hộ dẫn nạn nhân). Cần người dùng chuyển cuộc chat ra khỏi Zalo/Facebook, cần quyền can thiệp vào luồng chuyển tiền, và nhiều agent dàn trải ở ba nhóm người dùng.

**Nay:** dồn toàn bộ vào một chỗ nghẽn duy nhất và biến nó thành **một đội Fraud-Ops thu gọn gồm các agent, chuyên viên là người chỉ huy**.

Ba thay đổi cốt lõi:
1. **Đầu vào là những gì MoMo đã có hoặc lấy được hợp pháp**: phản ánh giao dịch rủi ro của người dùng, ticket CSKH, ảnh/ghi âm đính kèm báo cáo, nguồn công khai (báo chí, trang cảnh báo lừa đảo). Không cần truy cập Zalo hay chặn chat của ai.
2. **Chặn theo "chữ ký chiến dịch", không chỉ theo từng tài khoản.** Chặn một tài khoản thì kẻ lừa dùng tài khoản khác trong số 3.000. Hệ thống rút ra *chữ ký* của cả đường dây (kịch bản, nội dung chuyển khoản, nhịp tiền vào, tuổi tài khoản, cách rút tiền) để bắt cả tài khoản anh em chưa có ai báo cáo. Đây là cách duy nhất bảo vệ được nạn nhân đầu tiên của tài khoản mới.
3. **Không luật nào lên mà chưa bị tấn công thử.** Trước khi trình chuyên viên, luật đã được ước lượng chặn nhầm trên lịch sử, bị phản biện, và bị red-team thử lách.

## 2.2 Đội agent (cắm vào lớp sẵn có của MoMo, không thay thế)

| # | Agent | Làm gì | Đầu ra |
|---|---|---|---|
| 1 | **Điều Tra** | Đọc bằng chứng đa phương thức (ảnh chat, bill giả, mã QR, ghi âm) và chuẩn hóa thành thực thể | Hồ sơ vụ việc: STK, link, QR, tổ chức bị mạo danh, kịch bản, mốc thời gian |
| 2 | **Chiến Dịch** | Gom hồ sơ rời rạc vào đồ thị, nhận ra "vụ này cùng đường dây với vụ kia", rút chữ ký của cả đường dây | Hồ sơ chiến dịch + chữ ký + danh sách tài khoản nghi là anh em |
| 3 | **Thợ Luật** | Soạn luật ở hai tầng: tầng tài khoản (chặn/theo dõi) và tầng chữ ký (bắt tài khoản mới). Ánh xạ sang các mức cảnh báo Xanh/Vàng/Đỏ sẵn có | Luật dạng có cấu trúc, đọc được bằng mắt người |
| 4 | **Kiểm Thử** | Chạy luật trên lịch sử giao dịch (sandbox), ước lượng số giao dịch lừa bắt được và số giao dịch tốt bị chặn nhầm, thử ở chế độ "chạy bóng" | Báo cáo bắt/nhầm, danh sách giao dịch bị ảnh hưởng |
| 5 | **Phản Biện** | Tìm lý do bác luật: nhóm người dùng hợp lệ nào sẽ bị chặn (chuyển tiền cho người thân, cửa hàng nhỏ), luật có dễ bị lách không | Danh sách phản đối kèm bằng chứng, luật bị đề nghị siết hoặc nới |
| 6 | **Red-team** | Sinh biến thể kịch bản và hành vi tài khoản để thử lách luật trong sandbox; chạy trước khi trình duyệt và chạy nền liên tục | Tỷ lệ luật bị lách, lỗ hổng gửi ngược cho Thợ Luật |
| 7 | **Lời Cảnh Báo** | Viết lời cảnh báo khớp đúng kịch bản cho người chuyển tiền kế tiếp, nêu lý do cụ thể thay vì "giao dịch rủi ro" | Nội dung cảnh báo gắn với luật, đi qua giao diện cảnh báo sẵn có |

## 2.3 Luồng làm việc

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

## 2.4 Demo để giám khảo tự dùng thử

1. **Giám khảo vào vai chuyên viên.** Thả 3–5 bằng chứng vào hệ thống (mẫu có sẵn, hoặc ảnh chat tự dựng). Xem đội agent làm việc trực tiếp, chiến dịch hình thành trên đồ thị.
2. **Nhận thẻ quyết định**, thử bác hoặc sửa luật, xem ước lượng chặn nhầm đổi theo.
3. **Duyệt luật, rồi đổi sang vai người dùng.** Thử chuyển tiền vào một tài khoản **chưa từng được báo cáo nhưng cùng chữ ký**. Hệ thống chặn, kèm lời cảnh báo đúng kịch bản. Đây là khoảnh khắc "bảo vệ nạn nhân đầu tiên của tài khoản mới".
4. **Bảng điểm sandbox:** thời gian từ bằng chứng đến luật được duyệt (so với mốc làm tay), số tài khoản anh em bắt được, tỷ lệ chặn nhầm ước lượng, tỷ lệ luật bị red-team lách.

## 2.5 Kết quả mong đợi (chỉ đo trong sandbox, ghi rõ là sandbox)
- Thời gian từ bằng chứng đầu tiên đến luật được duyệt: **vài phút**, thay vì làm tay.
- Một tài khoản mới cùng đường dây bị chặn **trước khi có người báo cáo**.
- Mọi luật đều có ước lượng chặn nhầm, qua phản biện và red-team trước khi tới tay chuyên viên.

## 2.6 Phạm vi 11 ngày (nộp trước 23:59 ngày 03/12/2026)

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

## 2.7 Rủi ro và cách chặn
- **Trùng việc MoMo đã làm:** không làm lại chấm điểm giao dịch. Slide có một trang "MoMo đã có gì / chúng tôi thêm gì": MoMo có lớp chặn, chúng tôi rút ngắn đường từ bằng chứng đến luật.
- **Không có dữ liệu thật:** dùng dữ liệu tổng hợp, ghi rõ trong README (nguồn, phạm vi, công cụ AI đã dùng, theo thể lệ). Mọi con số chỉ là số sandbox.
- **Luật sai gây chặn nhầm:** con người duyệt cuối, có chế độ chạy bóng, có đường rút luật nhanh.
- **Red-team sinh kịch bản lừa:** chỉ chạy trong sandbox, không công khai, chỉ để phòng thủ.
- **Chi phí LLM:** hạn mức mỗi phiên, giới hạn tần suất.
