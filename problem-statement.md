# Problem Statement & Solution: Hệ miễn dịch đa agent chống lừa đảo thao túng tâm lý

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
- Nạn nhân có **hồ sơ trình báo hoàn chỉnh trong dưới 5 phút**, để báo cáo không còn là rào cản.
- Mọi luật chặn đều có ước lượng chặn nhầm, và **con người duyệt cuối**.

---

# PHẦN 2: SOLUTION: Hệ miễn dịch đa agent

## 2.1 Ý tưởng cốt lõi

Không làm lại lớp chấm điểm giao dịch của MoMo. Thay vào đó, **mở rộng tầm nhìn của nó ra phút 1–88 và sau phút 90**, và cho Fraud-Ops một **đội agent** để biến từng bằng chứng thành kháng thể trong vài phút.

Đội dùng ba nguồn tín hiệu mới mà MoMo hiện chưa có:
1. **Bằng chứng ngoài nền tảng:** người dùng chuyển cuộc chat, ảnh hoặc ghi âm sang bằng một chạm.
2. **Tình báo do mồi nhử AI moi được từ chính kẻ lừa.**
3. **Hồ sơ của nạn nhân sau khi mất tiền.** Mỗi lượt hỗ trợ nạn nhân cũng là một báo cáo chất lượng cao.

Đầu ra là tài khoản trung gian, kịch bản lừa và luật chặn, được **đẩy vào lớp phòng thủ sẵn có** (Graph Network, cảnh báo Xanh/Vàng/Đỏ).

## 2.2 Agent, gắn với từng khoảng trống

| Khoảng trống | Agent | Làm gì | Mức trong MVP |
|---|---|---|---|
| **A**: không biết hỏi ai, bằng chứng ở ngoài | **Đội quân nạn nhân ảo** (Decoy) | Người dùng chuyển cuộc chat với kẻ lừa sang, persona AI (bà cụ, sinh viên…) tiếp quản. Nó giữ chân kẻ lừa và moi ra STK trung gian, link, QR, tổ chức bị mạo danh. Đã có tiền lệ: O2 Daisy, Apate.ai + CommBank **[E§7]** | **Lõi** |
| **A** + **C**: báo cáo phi cấu trúc | **Điều Tra Viên** (Investigator) | Đọc bằng chứng đa phương thức (ảnh chat, bill, QR, ghi âm), chuẩn hóa thành thực thể, gom vào đồ thị chiến dịch, viết hồ sơ vụ án | **Lõi** |
| **C**: học chậm, sợ chặn nhầm | **Thợ Luật** + **Kiểm Thử** + **Phản Biện** | Thợ Luật viết luật chặn. Kiểm Thử chạy luật trên sổ cái giả lập để ước lượng chặn nhầm. Phản Biện tìm lý do bác luật. Chuyên viên duyệt | **Lõi** (Phản Biện là một bước gọi LLM thêm) |
| **B**: bơ vơ, không trình báo, bị lừa lần hai | **Cứu Hộ** (Responder) | Trấn an nạn nhân; hướng dẫn gọi hotline ngân hàng ngay; dựng dòng thời gian; soạn sẵn đơn tố giác và yêu cầu tra soát theo mẫu; cảnh báo các dịch vụ "lấy lại tiền". Người dùng bấm gửi. Mỗi hồ sơ chảy ngược về Điều Tra Viên | **Lõi** (evidence mạnh nhất, MoMo chưa có) |
| **A**: nhóm bị thao túng sâu | **Hộ Vệ** (Guardian) | Bổ sung cho cảnh báo sẵn có. Khi giao dịch có mức Vàng/Đỏ mà người dùng vẫn cố chuyển, Hộ Vệ hỏi 2–3 câu khớp đúng kịch bản lừa đã phát hiện và soi xem câu trả lời có mâu thuẫn không | **Gọn** |
| **C**: luôn bị động | **Kẻ Lừa AI** (Red Team) | Sinh kịch bản lừa mới, tấn công thử chính hệ thống, đo tỷ lệ phát hiện để vá lỗ hổng | **Gọn** (chạy theo lô khoảng 20 kịch bản) |
| **A**: cô lập | **Người Thân** (Kin) | Kéo người thân tin cậy vào cuộc khi rủi ro cao | Slide hoặc mô phỏng |
| **A**: chưa từng được tập dượt | **Vaccine** | Biến kịch bản của Kẻ Lừa AI thành buổi diễn tập cá nhân hóa | Slide hoặc mô phỏng |

## 2.3 Vòng lặp miễn dịch

```
[Phút 1–88]  Người dùng chuyển chat ──► Mồi nhử giữ chân kẻ lừa, moi STK trung gian / link / QR ─┐
[Sau phút 90] Nạn nhân ──► Cứu Hộ dựng hồ sơ (và tăng tỷ lệ trình báo) ───────────────────────┤
                                                                                             ▼
                                   Điều Tra Viên: chuẩn hóa → đồ thị chiến dịch → hồ sơ vụ án
                                                                                             ▼
                              Thợ Luật → Kiểm Thử (ước lượng chặn nhầm) → Phản Biện → CHUYÊN VIÊN DUYỆT
                                                                                             ▼
                [Phút 89–90] Lớp phòng thủ sẵn có + Hộ Vệ chặn người dùng kế tiếp
      (song song: Kẻ Lừa AI liên tục tấn công thử → lỗ hổng mới → Thợ Luật vá)
```

**Future Workspace:** chuyên viên Fraud-Ops không còn tự ghép từng báo cáo. Họ là **chỉ huy một đội agent** trong War Room: xem chiến dịch hình thành theo thời gian thực, duyệt hoặc bác luật, và ra quyết định.

## 2.4 Demo để giám khảo tự dùng thử

1. **Đấu trường (Khoảng trống A + C):** giám khảo đóng vai kẻ lừa và có 3 phút để lừa bà Tư (persona AI). War Room hiện theo thời gian thực: kịch bản bị nhận diện, STK bị trích ra, luật chặn được sinh kèm ước lượng chặn nhầm, rồi giám khảo bấm duyệt.
2. **Người dùng thứ hai:** giám khảo chuyển sang vai người dùng khác và thử chuyển tiền vào đúng STK đó. Hệ thống chặn ngay, kèm giải thích nguồn gốc cảnh báo.
3. **Giờ vàng (Khoảng trống B):** giám khảo đóng vai nạn nhân "vừa chuyển 20 triệu". Cứu Hộ dẫn từng bước, xuất được hồ sơ trình báo trong dưới 5 phút, và hồ sơ đó xuất hiện trong War Room như một báo cáo mới.
4. **Bảng điểm:** thời gian giữ chân, thời gian từ bằng chứng đến luật chặn, số người dùng được bảo vệ trong sandbox.

## 2.5 Phạm vi và lịch (còn 11 ngày, nộp trước 23:59 ngày 03/12/2026)

| Ngày | Việc |
|---|---|
| 22–24/11 | Sổ cái giả lập + dữ liệu tổng hợp (kịch bản lừa ở Việt Nam). Điều Tra Viên. **Song song:** khảo sát khoảng 30 người, phỏng vấn 5 nạn nhân |
| 25–27/11 | Mồi nhử (1–2 persona) + Đấu trường. **Gửi câu hỏi BTC trước 23:59 ngày 27/11** |
| 28–29/11 | Thợ Luật + Kiểm Thử + Phản Biện + War Room |
| 30/11 | Cứu Hộ |
| 01/12 | Hộ Vệ + Kẻ Lừa AI chạy lô |
| 02/12 | Ổn định hệ thống, tài khoản dùng thử, giới hạn tần suất |
| 03/12 | Video 3 phút, slide 10 trang, hướng dẫn 1 trang A4, README, nộp bài |

**Hạ tầng tối thiểu:** bộ điều phối agent dùng LLM có gọi công cụ; Postgres cho sổ cái và đồ thị chiến dịch; War Room cập nhật qua WebSocket; deploy online và giữ sống đến hết ngày 11/12.

## 2.6 Rủi ro và cách chặn
- **Trùng việc MoMo đã làm:** không làm lại chấm điểm giao dịch; ghi rõ "bổ sung tín hiệu cho lớp sẵn có". Slide phải có một trang "MoMo đã có gì / chúng tôi thêm gì".
- **AI sinh kịch bản lừa:** chỉ chạy trong sandbox, không công khai, chỉ dùng để phòng thủ và tập dượt.
- **Mồi nhử:** chỉ chạy trên các cuộc chat do chính người dùng chuyển sang; không chuyển tiền thật; không giả danh người thật.
- **Cứu Hộ:** chỉ soạn hồ sơ và hướng dẫn, người dùng tự gửi. Không hứa lấy lại được tiền.
- **Số liệu:** chỉ công bố con số đo trong sandbox và ghi rõ là sandbox; nhận định nào chưa có số liệu thì gắn nhãn giả thuyết.
- **Chi phí LLM:** giới hạn tần suất và đặt hạn mức cho Đấu trường.
- **Dữ liệu cá nhân:** chỉ dùng dữ liệu tổng hợp; README khai báo nguồn, phạm vi sử dụng và các công cụ AI đã dùng, theo Điều 12 của thể lệ.
