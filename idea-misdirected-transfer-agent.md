# GiveUs50M: Agent Chuyển Nhầm Tiền (bản nâng cấp)

> Bản nâng cấp ngày 23/11/2026 từ ý tưởng gốc "Agent chuyển nhầm tiền".
> **[Giả thuyết]** là nhận định chưa có số liệu, sẽ đo trong sandbox hoặc hỏi BTC.
> **[Pháp lý]** là điều đọc từ báo/luật sư, chưa đối chiếu văn bản gốc; cần pháp chế duyệt trước khi dùng ngoài cuộc thi.
> Chủ đề cuộc thi: **Trợ lý AI** (trợ lý thanh toán) + **Chống lừa đảo**.

---

## PROBLEM STATEMENT

### Vấn đề
Chuyển nhầm xảy ra trong một giây: gõ thừa số 0, chọn nhầm người trùng tên trong danh bạ, bấm chuyển hai lần. Chuyển khoản là tức thời và **không hủy lệnh được**. Với liên ngân hàng, người chuyển phải tra soát qua ngân hàng của mình, ngân hàng chỉ gửi điện sang bên nhận và **không bảo đảm thu hồi**; nếu người nhận không đồng ý trả thì người chuyển phải tự đi kiện ([cafef](https://cafef.vn/chuyen-nham-vao-tai-khoan-nguoi-la-lay-lai-bang-cach-nao-188261022001122945.chn), [Finhay](https://www.finhay.com.vn/chuyen-khoan-nham-co-lay-lai-duoc-khong)). Trên MoMo, người chuyển chỉ có nút "Trò chuyện" với người nhận.

Có bốn nỗi đau, và cái thứ tư thường bị bỏ sót:

1. **Không có "phanh" đúng lúc.** Màn xác nhận hiện nay chỉ hỏi "Bạn chắc chứ?", ai cũng bấm qua. Nó không biết 20 triệu là bất thường với người này.
2. **Sau khi nhầm, người dùng bơ vơ.** Không biết nhắn gì cho lịch sự, không biết lưu bằng chứng gì, không biết khi nào nên nhờ ngân hàng, khi nào nên báo công an. Nhiều người bỏ cuộc.
3. **Người nhận cũng khổ.** Người nhận tiền nhầm thật thà muốn trả nhưng sợ: trả vào đâu, nếu "người chuyển" là kẻ lừa thì sao.
4. **Kẻ lừa biến chính nỗi sợ đó thành vũ khí.** Công an Hà Nội, VPBank và nhiều báo đã cảnh báo chiêu: cố tình chuyển một khoản nhỏ, kèm biên lai giả, rồi giục nạn nhân hoàn trả **sang tài khoản khác**, hoặc giả làm nhân viên thu hồi nợ đòi như khoản vay ([nhandan](https://nhandan.vn/ocop/cong-an-ha-noi-canh-bao-lua-dao-chuyen-khoan-nham-post678353.html), [vpbank](https://www.vpbank.com.vn/bi-kip-va-chia-se/retail-story-and-tips/account/lua-dao-chuyen-khoan-nham), [tapchitoaan](https://tapchitoaan.vn/co-tinh-chuyen-tien-nham-thu-doan-tinh-vi-nham-lua-dao-ep-vay-nang-lai)). Người nhận không có cách nào phân biệt "nhầm thật" với "bẫy" nên hoặc phớt lờ người nhầm thật, hoặc dính bẫy.

### Vì sao cách hiện tại không đủ
- Người chuyển nhầm thật và kẻ lừa dùng chung một câu: "Anh ơi em chuyển nhầm, trả em với." Chat tự do không giúp bên nào tin bên kia.
- Quy trình đòi lại nằm ngoài ứng dụng (giấy tờ, nhiều ngày, tùy thiện chí), nên người nhận tốt bụng cũng ngại.
- Bằng chứng "đã yêu cầu hoàn trả" rải rác trong tin nhắn, không có mốc thời gian đáng tin. Luật hình sự về chiếm giữ trái phép tài sản chỉ đặt ra **sau khi chủ tài sản đã yêu cầu trả lại** và chỉ từ mức 10 triệu đồng **[Pháp lý: Điều 176 BLHS 2015; Điều 579 BLDS 2015 về nghĩa vụ hoàn trả; [nguồn](https://luatminhkhue.vn/nguoi-pham-toi-chiem-giu-trai-phep-tai-san-bi-xu-ly-ra-sao.aspx)]**. Không có yêu cầu có dấu thời gian thì khó chứng minh.

### Nguyên nhân gốc
Hai bên không có **kênh trả tiền mà cả hai cùng tin được**. Người nhận không biết yêu cầu có thật không; người chuyển không có cách ép buộc nên chỉ trông vào thiện chí. Kẻ lừa sống trong khoảng trống tin cậy đó.

### Target user
- **Người chuyển tiền hằng ngày**, nhất là người lớn tuổi và người hay chuyển khoản lớn (lỗi gõ nhầm, nhầm người).
- **Người vô tình nhận tiền chuyển nhầm** (cần cách trả an toàn, và cần biết khi nào đó là bẫy).
- **Đội chăm sóc khách hàng MoMo**: nhận phiếu "chuyển nhầm", mỗi phiếu tốn công hỏi lại, đọc ảnh chụp, đối chiếu giao dịch.

### Một câu
> Chuyển nhầm là bài toán **lòng tin hai chiều**: người nhầm cần cách đòi lại mà người nhận dám tin, và người nhận cần cách phân biệt người nhầm thật với kẻ lừa. Hôm nay chưa bên nào có.

---

## SOLUTION

### Ý tưởng cốt lõi: "Hoàn trả khép kín"
Điểm nâng cấp lớn nhất so với bản gốc. Nút hoàn trả không chỉ là tiện lợi, nó là **cơ chế chống lừa bằng thiết kế**:

- Màn hoàn trả **không có ô nhập số tài khoản và không có ô nhập số tiền**. Tài khoản đích và số tiền bị khóa bằng đúng giao dịch gốc.
- Vì vậy mọi yêu cầu kiểu "trả vào tài khoản khác", "cộng thêm phí", "trả 110%" **không thể thực hiện qua kênh chính thức**, và agent biết ngay đó là cờ đỏ.
- Quy tắc cho người dùng đơn giản đến mức nhớ được: *"Chỉ có một cách trả: bấm nút trong ứng dụng. Ai bảo trả cách khác là lừa."*

### Agent là gì và không phải là gì
- **AI làm phần hiểu và nói**: đọc ngữ cảnh, so hành vi, soạn lời, đọc phản hồi của người nhận, phân loại rủi ro, lập hồ sơ.
- **Luật cứng làm phần tiền**: mọi bước có tiền di chuyển do state machine xác định trong code, **không do LLM quyết định**. Agent không phong tỏa, không tự trừ tiền, không phân xử ai đúng. Ghi rõ điều này trong slide để trả lời câu "AI sai thì sao?".

### Ba thời điểm, bốn agent

| # | Thời điểm | Agent | Giải quyết nỗi đau | Việc AI làm |
|---|---|---|---|---|
| 1 | Trước khi chuyển | **Hộ Vệ** | #1 không có phanh | So giao dịch với thói quen riêng của người dùng, nói rõ lý do bằng lời đời thường |
| 2 | Sau khi nhầm | **Đòi Giúp** | #2 bơ vơ | Soạn lời nhắn, lập hồ sơ, nhắc theo lịch, đọc phản hồi |
| 3 | Khi nhận tiền | **Tấm Khiên** | #3 và #4 người nhận không biết tin ai | Phân loại "nhầm thật hay bẫy", cảnh báo, hướng dẫn trả đúng kênh |
| 4 | Khi cần can thiệp người | **Hồ Sơ** | #2 và CSKH quá tải | Đóng gói chứng từ cho tra soát ngân hàng hoặc trình báo; tóm tắt vụ cho CSKH |

#### 1. Hộ Vệ (chặn trước): chỉ hỏi khi đáng hỏi
Tín hiệu, tính **trên lịch sử của chính người dùng**, không cần dữ liệu người khác:
- **Số tiền lệch**: gấp nhiều lần mức thường chuyển cho người này, hoặc thừa số 0 (20.000.000 vs 2.000.000 trong lịch sử).
- **Người nhận lệch**: chọn người trùng/na ná tên với người thường chuyển ("Nguyễn Văn An" vs "Nguyễn Văn Anh"), số tài khoản gần giống một số đã lưu (đảo hai chữ số).
- **Lặp**: cùng số tiền, cùng người, trong vài phút.
- **Lệch ngữ cảnh**: lời nhắn nói "tiền chợ" mà số tiền 20 triệu.

Thiết kế để không gây mệt mỏi cảnh báo (nguy cơ lớn nhất của tính năng này):
- Chỉ bật khi độ tin cậy cao; mục tiêu cảnh báo sai thấp (đo trong sandbox, xem phần kết quả).
- Một câu, một lý do, hai nút: "Đúng rồi, chuyển" / "Sửa lại". Với "Sửa lại", điền sẵn số tiền gợi ý.
- **Chế độ cho người lớn tuổi**: đọc to số tiền bằng chữ ("hai mươi triệu đồng") và tên người nhận.
- Người dùng bấm "đúng rồi" thì agent học: lần sau cùng mức này không hỏi nữa.

#### 2. Đòi Giúp (sau khi nhầm): từ "tôi nhầm rồi" đến hồ sơ hoàn chỉnh
Người chuyển bấm **"Tôi chuyển nhầm"** ngay trong màn giao dịch. Agent chạy một chuỗi có trạng thái:

```
Tôi chuyển nhầm
   │
   ▼
 Xác minh yêu cầu (nhầm thật? đã từng chuyển cho người này? là cửa hàng/giao dịch mua bán?)
   │  ├─ có dấu hiệu mua bán hợp lệ ──► chuyển sang khiếu nại giao dịch, không dùng luồng "nhầm"
   ▼
 T+0   Gửi yêu cầu hoàn trả chính thức (huy hiệu xác thực trong app) + nút "Hoàn tiền 1 chạm"
   │      lưu: nội dung, thời điểm gửi, thời điểm xem, thời điểm phản hồi (bất biến)
   ▼
 T+24h Nhắc lần 1 (lịch sự)         T+72h Nhắc lần 2 (nêu rõ đã có yêu cầu có dấu thời gian)
   │
   ├─ Người nhận bấm trả ──► tiền về đúng tài khoản gốc, đúng số tiền ──► đóng vụ
   ├─ Người nhận từ chối + lý do ──► agent DỪNG, không tranh luận, chuyển sang Hồ Sơ
   └─ Im lặng đến T+7 ngày ──► Hồ Sơ soạn đơn, người dùng duyệt rồi mới gửi
```

Giọng điệu là một quy tắc thiết kế: **không đe dọa**. Lời nhắn nêu sự việc, số tiền, nút trả, và việc người nhận có quyền từ chối. Việc nhắc tới quy định pháp luật chỉ xuất hiện ở bước Hồ Sơ, và chỉ ở dạng tham khảo (vì dưới 10 triệu thì ngưỡng hình sự còn chưa tới, đe dọa sẽ vừa sai vừa phản tác dụng). Các mốc T+24h/72h/7 ngày là tham số **[Giả thuyết]**, chỉnh được.

#### 3. Tấm Khiên (bảo vệ người nhận)
Khi có khoản tiền vào từ người **chưa từng giao dịch** với người nhận, hoặc người nhận bị một người nhắn "em chuyển nhầm":
- **Có yêu cầu chính thức trong app, khớp giao dịch** → hiện: "Đây là yêu cầu hoàn trả thật. Bấm trả để tiền về đúng người đã gửi. Bạn có quyền từ chối."
- **Không có yêu cầu trong app, nhưng có người nhắn ngoài app** (Zalo, SMS, gọi điện) đòi trả → cảnh báo đỏ: "Không có yêu cầu hoàn trả nào trong ứng dụng. Đừng chuyển cho ai."
- **Dấu hiệu bẫy**, mỗi dấu hiệu cộng điểm: đòi trả sang tài khoản khác; đòi cộng phí/lãi; biên lai là ảnh chụp thay vì giao dịch có trong sổ; giục gấp; số tiền nhỏ lạ (500k); người gửi mới mở tài khoản; đồng thời nhiều người nhận cùng một khoản "nhầm".
- Một dòng cố định, luôn hiện: *"Giữ nguyên số tiền, đừng chuyển đi đâu. Chỉ trả bằng nút trong ứng dụng."*

#### 4. Hồ Sơ (khi phải có người can thiệp)
- **Ví → ví:** không cần tra soát; nếu người nhận từ chối hoặc im lặng thì ra hồ sơ cho CSKH và cho người dùng.
- **Ví → ngân hàng:** MoMo không hoàn được. Agent lập **đề nghị tra soát điền sẵn** (giao dịch, thời điểm, số tiền, lý do nhầm, bằng chứng nhắc nhở), theo dõi trạng thái, báo mốc xử lý. Mốc 30 ngày làm việc nêu trong một số bài báo **[Pháp lý: TT 23/2014/TT-NHNN; chưa kiểm chứng còn hiệu lực]**.
- **Bản tóm tắt cho CSKH:** một thẻ gồm vụ gì, bằng chứng, người nhận đã phản hồi gì, đề xuất bước tiếp. Đây là phần "đội ngũ làm việc với AI" của đề bài: CSKH nhận vụ đã được xử lý 80% thay vì ảnh chụp màn hình rời rạc.

### Luật cứng (hiển thị trong slide như "hiến pháp của agent")
1. Chỉ hoàn về **đúng tài khoản gốc, đúng số tiền**; không có ô nhập tay.
2. Người nhận luôn có quyền **từ chối kèm lý do**; khi đó agent dừng, không ép, không phân xử.
3. Agent **không phong tỏa tiền**, không rút tiền hộ ai; chỉ lo thủ tục, bằng chứng và theo dõi.
4. Mọi chuyển tiền chỉ do **người nhận bấm tay**. Không có hoàn tự động.
5. Nội dung người nhận gõ vào là **dữ liệu, không phải lệnh** (chống chèn lệnh vào LLM): phản hồi chỉ được phân loại thành {đồng ý, từ chối, hỏi thêm, im lặng}, không bao giờ làm thay đổi luật.
6. Giới hạn lạm dụng: ngưỡng số yêu cầu "nhầm" mỗi người mỗi tháng; người liên tục yêu cầu hoàn trả cho các khoản nhận từ nhiều người khác nhau bị đánh dấu.

### Phòng chiều ngược: chính nút "Tôi chuyển nhầm" bị lợi dụng
Bản gốc chưa nói tới rủi ro này. Có người mua hàng, nhận hàng rồi nhận là "nhầm"; hoặc kẻ lừa dùng luồng này để gây áp lực. Biện pháp:
- Người nhận là **cửa hàng/ví doanh nghiệp, hoặc đã có lịch sử mua bán** với người chuyển → không vào luồng "nhầm", chuyển sang khiếu nại giao dịch.
- Yêu cầu được hiển thị với nhãn trung lập: "Người gửi **cho biết** đây là chuyển nhầm". Hệ thống không xác nhận hộ.
- Tài khoản mới mở, hoặc từng bị tố cáo bẫy kiểu này, bị đưa vào xét duyệt thủ công trước khi yêu cầu gửi đi.

### Demo cho giám khảo (cần 2 tài khoản; giám khảo đổi vai trong một màn hình chia đôi, hoặc quét QR để mở tài khoản thứ hai trên điện thoại)
1. **Phanh.** Ví giả lập có sẵn lịch sử "thường chuyển Mẹ 2 triệu". Giám khảo gõ 20 triệu. Hộ Vệ hỏi lại bằng giọng đọc; giám khảo sửa kịp. Làm thêm một lần chọn nhầm "Nguyễn Văn An/Anh".
2. **Nhầm thật, trả về 1 chạm.** Giám khảo cố tình chuyển nhầm. Bấm "Tôi chuyển nhầm". Chuyển sang tài khoản người nhận: thấy yêu cầu có huy hiệu, bấm "Hoàn tiền". Tiền về đúng tài khoản gốc. Giám khảo thử sửa số tài khoản đích: **không có ô để sửa**.
3. **Bẫy.** "Người lạ" tự động chuyển 500k rồi nhắn: "Em chuyển nhầm, anh trả vào STK này kèm 50k phí nhé." Tấm Khiên báo đỏ, chỉ rõ ba dấu hiệu (tài khoản khác, có phí, không có yêu cầu trong app).
4. **Nhầm sang ngân hàng.** Giám khảo chuyển nhầm sang ngân hàng giả lập. Hồ Sơ xuất bản đề nghị tra soát điền sẵn (PDF) và đếm ngược mốc theo dõi.
5. **Bảng điểm sandbox** (khoảng 20 giây trong video): xem bên dưới.

### Kết quả mong đợi (chỉ đo trong sandbox, ghi rõ là sandbox)
- **Hộ Vệ**: trên bộ giao dịch tổng hợp có gắn nhãn (bình thường + lỗi gõ 0 + nhầm người + lặp), đo tỷ lệ bắt được lỗi và tỷ lệ **cảnh báo thừa trên giao dịch bình thường**. Cả hai con số đều công bố, không chỉ con số đẹp.
- **Tấm Khiên**: trên một tập kịch bản tin nhắn "chuyển nhầm thật" vs "bẫy" (viết tay đa dạng, gồm biến thể ngôn ngữ Zalo), đo độ chính xác phân loại và tỷ lệ báo nhầm người nhầm thật là kẻ lừa.
- **Đòi Giúp**: thời gian từ bấm "Tôi chuyển nhầm" đến có hồ sơ hoàn chỉnh (vài giây, so với hàng giờ làm tay).
- **Tiềm năng tác động [Giả thuyết]**: số phiếu CSKH về chuyển nhầm giảm; số vụ bẫy "chuyển nhầm" bị chặn. Sẽ hỏi BTC xem có số liệu phiếu hỗ trợ không; không có thì nêu là ước lượng.

### Vì sao cần AI mà không chỉ là luật?
Giám khảo sẽ hỏi câu này. Trả lời thẳng: phần chạm vào tiền là luật cứng, cố ý. AI cần ở bốn chỗ luật không làm được: (1) so tên/lời nhắn/số tiền theo **ngữ nghĩa** và thói quen từng người; (2) **đọc và phân loại** câu chữ tự do của người nhận và của kẻ lừa; (3) soạn lời nhắn đúng giọng cho từng cặp quan hệ; (4) lập hồ sơ và tóm tắt từ dữ liệu rời. Nếu bỏ AI, hai phần đầu mất hẳn.

### Phạm vi 11 ngày (nộp trước 23:59 ngày 03/12/2026)

| Ngày | Việc |
|---|---|
| 23–25/11 | Ví giả lập 2 bên + sổ cái, state machine hoàn trả khép kín, dữ liệu tổng hợp |
| 26–27/11 | Hộ Vệ + giao diện chuyển tiền. **Gửi câu hỏi BTC trước 23:59 ngày 27/11** |
| 28–29/11 | Đòi Giúp: lời nhắn, lịch nhắc, hộp thư người nhận, nút 1 chạm |
| 30/11 | Tấm Khiên + bộ kịch bản bẫy |
| 01/12 | Hồ Sơ (PDF tra soát), thẻ CSKH, bảng điểm sandbox |
| 02/12 | Ổn định, tài khoản dùng thử, giới hạn tần suất LLM |
| 03/12 | Video 3 phút, slide 10 trang, hướng dẫn 1 trang A4, README, nộp bài |

**Cắt nếu thiếu thời gian (theo thứ tự):** thẻ CSKH → chế độ đọc to → ngân hàng giả lập (chỉ để ở slide). **Không cắt:** Hộ Vệ, hoàn trả khép kín, Tấm Khiên: đó là ba khoảnh khắc demo.

### Câu hỏi gửi BTC (hạn 27/11)
1. Có số liệu hoặc ước lượng số phiếu hỗ trợ "chuyển nhầm" và tỷ lệ thu hồi hiện tại không?
2. Có được dùng ví/tài khoản giả lập mô phỏng giao dịch ví-sang-ví và ví-sang-ngân hàng không (không gọi hệ thống thật)?
3. Có giới hạn nào về việc dùng LLM bên ngoài hoặc dữ liệu tổng hợp không?

### Rủi ro và cách chặn
- **Mệt mỏi cảnh báo:** chỉ bật khi tín hiệu mạnh, học từ "đúng rồi", công bố tỷ lệ cảnh báo thừa.
- **Bị chính luồng này lợi dụng:** các lớp ở "Phòng chiều ngược" và giới hạn tần suất.
- **Rủi ro pháp lý:** agent không kết luận ai đúng, không đe dọa, dẫn pháp luật chỉ như tham khảo, mọi đơn do người dùng duyệt trước khi gửi. Các điều khoản trong file này cần pháp chế kiểm tra.
- **Riêng tư:** Hộ Vệ chỉ dùng lịch sử của chính người dùng; người nhận không thấy lịch sử của người gửi.
- **Lời nhắn giả mạo ngoài app:** bởi vì mọi yêu cầu thật chỉ tồn tại trong app, việc không có yêu cầu trong app tự nó là bằng chứng.
- **Không có dữ liệu thật:** dùng dữ liệu tổng hợp, ghi rõ trong README (nguồn, phạm vi, công cụ AI đã dùng). Mọi con số chỉ là số sandbox.
- **Chi phí LLM:** hạn mức mỗi phiên.

---

### Nguồn tham khảo
- Điều 176 BLHS (chiếm giữ trái phép tài sản, yêu cầu trả lại, ngưỡng 10 triệu): [luatminhkhue.vn](https://luatminhkhue.vn/nguoi-pham-toi-chiem-giu-trai-phep-tai-san-bi-xu-ly-ra-sao.aspx); bản án phúc thẩm Tiền Giang về tiền chuyển nhầm: [luatvietnam](https://static3.luatvietnam.vn/uploaded/LawJudgs/docs/2024/06/07/ban-an-23-2023-hs-pt-tien-giang-011425.pdf)
- Quy trình tra soát, nghĩa vụ hoàn trả: [cafef](https://cafef.vn/chuyen-nham-vao-tai-khoan-nguoi-la-lay-lai-bang-cach-nao-188261022001122945.chn), [Finhay](https://www.finhay.com.vn/chuyen-khoan-nham-co-lay-lai-duoc-khong), [baolamdong](https://baolamdong.vn/nguoi-nhan-tien-chuyen-nham-co-nghia-vu-hoan-tra-391719.html)
- Lừa đảo "chuyển nhầm": [nhandan](https://nhandan.vn/ocop/cong-an-ha-noi-canh-bao-lua-dao-chuyen-khoan-nham-post678353.html), [vpbank](https://www.vpbank.com.vn/bi-kip-va-chia-se/retail-story-and-tips/account/lua-dao-chuyen-khoan-nham), [tapchitoaan](https://tapchitoaan.vn/co-tinh-chuyen-tien-nham-thu-doan-tinh-vi-nham-lua-dao-ep-vay-nang-lai)
