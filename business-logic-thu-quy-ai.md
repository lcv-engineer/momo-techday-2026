# Business: Thủ quỹ AI

> Ngày viết: 27/11/2026. Dựa trên [idea-thu-quy-ai.md](idea-thu-quy-ai.md). **Đây là tài liệu business duy nhất**: thị trường, định vị, phản biện, quy tắc nghiệp vụ. Chưa bàn công nghệ; tech spec và thiết kế high level viết sau, theo tài liệu này.
>
> Quy ước độ tin cậy: **[KĐ]** đã kiểm tra trên nguồn trong phiên này (có link ở §13). **[SL]** suy luận từ nguồn, chưa kiểm chứng. **[CXN]** chưa xác nhận, phải hỏi MoMo/BTC hoặc kiểm tra trong app. Số mặc định có ⚙ là đề xuất, chủ quỹ chỉnh được.

---

## 1. Tóm tắt một trang

**Vấn đề.** Góp tiền nhóm (cưới, quà, phúng viếng, du lịch, gia đình) ở Việt Nam là việc thường xuyên, nhưng phần khổ nhất là **thu**: nhắc từng người, dò sao kê, ngại đòi vì sợ mất lòng; và **giải trình**: một khoản chi mập mờ là cả nhóm nghi ngờ.

**MoMo đã có gì.** Tính năng Quỹ (trước 07/2025 tên là Quỹ Nhóm) đã giải quyết phần **giữ tiền**: góp bằng ví hoặc QR ngân hàng, lịch sử thu chi hiện cho mọi thành viên, chủ quỹ đặt lời nhắc định kỳ, chuyển tiền và thanh toán thẳng từ quỹ, sinh lời 4%/năm qua Túi Thần Tài, thưởng 20.000đ vào quỹ cho mỗi người dùng mới góp lần đầu **[KĐ]**.

**MoMo chưa có gì** (theo các trang công khai đã đọc): theo dõi **ai còn nợ bao nhiêu**, nhắc **riêng từng người** theo đúng giọng của dịp, ghi nhận **tiền mặt**, **hóa đơn** cho khoản chi, **biểu quyết** (hiện chỉ chủ quỹ duyệt), **chia và cân bằng** chi phí, kế hoạch chuyến đi, và mọi tính năng AI cho Quỹ **[KĐ: không được nhắc tới]**.

**Sản phẩm.** Thủ quỹ AI là một agent nằm trên Quỹ có sẵn. Nó **làm thay người thủ quỹ phần việc khó xử**: đòi, đối soát, giải trình, chia. Tiền vẫn nằm trong Quỹ MoMo. Agent không tự chi tiền.

**Câu chuyện xuyên suốt:** *agent đóng vai người khó tính để cả nhóm khỏi mất lòng.* Với chuyến đi (P0), agent làm bốn việc mà không ai muốn làm: **đòi tiền**, **giữ giao kèo** khi có người muốn bùng, **gác cổng chi tiêu** khi cả nhóm quẹt chung từ quỹ, và **chốt sổ công bằng** tới từng món ăn.

**Vì sao thắng.** Các app chia tiền (Splitwise, Tricount, Venmo Groups) chỉ **ghi nợ sau khi đã chi**, còn các ví (MoMo Quỹ, Cash App Pools, PayPal Pools) chỉ **gom tiền trước**. Không ai làm trọn vòng **gom trước → chi minh bạch → cân bằng sau** và đứng ra **đòi giúp**. Thủ quỹ AI làm trọn vòng đó, trên ví có hơn 30 triệu người dùng **[KĐ: số MoMo tự công bố]**.

**MoMo được gì.** (1) Người dùng mới: người ngoài MoMo góp qua QR ngân hàng, rồi được kéo vào ví qua chương trình thưởng đã có. (2) Tiền nằm lại lâu hơn: quỹ du lịch tích lũy nhiều tháng trong Túi Thần Tài. (3) Giao dịch chi từ quỹ. (4) Sản phẩm tín dụng chỉ khi người dùng tự chọn (§8.3).

---

## 2. Thị trường và đối thủ

### 2.1 Trong nước

| Sản phẩm | Có gì | Thiếu gì so với Thủ quỹ AI |
|---|---|---|
| **MoMo Quỹ** | Góp ví + QR ngân hàng (từ 12/2024); lịch sử minh bạch; nhắc định kỳ do chủ quỹ đặt; chuyển/thanh toán từ quỹ (từ 11/2024); 4%/năm; công khai hoặc riêng tư; thành viên xin rút, chủ quỹ duyệt **[KĐ]** | Không theo dõi nghĩa vụ từng người, không nhắc riêng theo dịp, không tiền mặt, không hóa đơn, không biểu quyết, không chia/cân bằng, không AI **[KĐ: không nhắc tới]** |
| **Techcombank** (Quỹ nhóm trong TCB Friend Banking) | Chủ quỹ mời thành viên, thành viên xem giao dịch **[KĐ: theo điều khoản]** | Chưa đọc chi tiết tính năng **[CXN]** |
| **HDBank** Quỹ nhóm | Tối đa 100 quỹ/khách, 100 thành viên/quỹ, hạn mức 100 triệu **[KĐ: theo một bài báo]** | Chưa đọc chi tiết **[CXN]** |
| **Cake** "Quỹ chung" | Có nhắc tới trên báo **[KĐ]** | Không có chi tiết **[CXN]** |
| **ZaloPay** | Chuyển tiền, lì xì trong Zalo **[KĐ]** | Không tìm thấy tính năng quỹ nhóm **[KĐ: tìm không ra, không có nghĩa là không có]** |

**Kết luận:** "quỹ nhóm" đã là tính năng phổ thông ở ví và ngân hàng số Việt Nam **[SL]**. **Cạnh tranh bằng việc giữ tiền thì không còn khác biệt.** Khác biệt phải nằm ở phần *vận hành quỹ*, đúng phần thủ quỹ đang làm bằng tay.

### 2.2 Quốc tế (để biết người dùng đã quen với gì)

| Sản phẩm | Điểm chính | Bài học |
|---|---|---|
| **Splitwise** | Ghi nợ nhóm; "Simplify debts" gộp thành ít giao dịch nhất; bản Pro trả phí, bản miễn phí giới hạn số khoản/ngày và bị chê vì việc này **[KĐ]** | Gộp nợ là **mặc định người dùng mong đợi**. Khóa tính năng cơ bản sau tường phí làm mất người dùng |
| **Tricount** (bunq mua lại) | Miễn phí, ảnh hóa đơn, chế độ offline, tự nhận hơn 17 triệu người dùng **[KĐ: tự công bố]** | Ảnh hóa đơn + chia đều là chuẩn tối thiểu |
| **Venmo Groups** (11/2023) | Thành viên nào cũng ghi được khoản chi, tự tính ai nợ ai, tối đa 30 người/nhóm **[KĐ]** | Cho **mọi thành viên** ghi khoản ứng, không chỉ chủ quỹ |
| **Cash App Pools** (07/2025) | Đặt mục tiêu, chia sẻ link, **người không dùng Cash App vẫn góp được** qua Apple Pay/Google Pay; chủ pool đóng và rút về ví **[KĐ]** | Cho **người ngoài ví** góp là vòng lặp tăng trưởng. MoMo đã có QR ngân hàng cho việc này |
| **PayPal Money Pools** | Ra mắt 2017, **đóng 11/2021**, quay lại 11/2024 vì "nhu cầu khách hàng cao" **[KĐ]** | Gom tiền thuần túy không đủ giữ chân; nhu cầu có thật nhưng sản phẩm phải làm thêm việc |

**Bài học tổng hợp:** chuẩn thị trường đã có (gom tiền, ghi chi, gộp nợ, ảnh hóa đơn) thì **phải có, nhưng không phải là thứ để thắng**. Phần không ai làm: **đòi giúp mà không mất lòng**, **chi có kiểm soát**, và **trọn vòng đời chuyến đi**.

### 2.3 Vì sao nỗi đau này có thật
- Không tìm thấy khảo sát định lượng ở Việt Nam về việc ngại đòi tiền **[KĐ: tìm không ra]**. Báo chí có nhiều câu chuyện người cho vay không dám đòi vì nể nang, sợ mất tình **[KĐ]**.
- Ở Anh, 46% người không đòi lại tiền bạn bè nợ vì ngại **[KĐ: khảo sát được trích trên Yahoo]**. Đây là số liệu nước ngoài, chỉ dùng để minh họa, không suy ra cho Việt Nam.
- **Việc cần làm trước demo:** khảo sát nhanh 30–50 người quen (Google Form, 5 câu) để có số liệu của chính đội. **Không được đưa số tự đoán vào slide.**

---

## 3. Định vị

**Một câu:** *Thủ quỹ AI đòi tiền giúp bạn, không ai mất lòng; giữ kèo đi chơi không ai bùng; chi tiền có hóa đơn và cả nhóm gật đầu; tới cuối, ai cũng bỏ ra đúng phần của mình.*

**Không phải:** một app chia tiền mới; một ví mới; một chatbot hỏi đáp.

| Người dùng | Việc họ thuê sản phẩm làm | Thước đo |
|---|---|---|
| Chủ quỹ | Thu đủ tiền đúng hạn mà không phải tự đòi; không bị nghi ngờ | % quỹ thu đủ trước hạn; số lần chủ quỹ phải tự nhắn |
| Thành viên | Biết mình còn nợ bao nhiêu, góp 1 chạm; tin là tiền được dùng đúng | Thời gian từ lúc nhắc tới lúc góp; số khiếu nại sau tất toán |
| MoMo | Người dùng mới, tiền nằm lại, giao dịch | Người dùng mới đến từ QR quỹ; số dư bình quân và số ngày tiền nằm trong quỹ; giá trị chi từ quỹ |

---

## 4. Phản biện các quyết định lớn

Mỗi quyết định: lập luận ủng hộ, lập luận phản đối, kết luận.

### D1. Làm agent trên Quỹ có sẵn, hay làm sản phẩm riêng?
- **Ủng hộ làm trên Quỹ:** MoMo đã có hạ tầng giữ tiền, QR, sinh lời, chương trình thưởng. Cuộc thi là của MoMo. Làm riêng thì phải giải thích lại những thứ đã có.
- **Phản đối:** giám khảo có thể hỏi "MoMo đã có nhắc định kỳ rồi, các bạn thêm gì?".
- **Kết luận:** làm trên Quỹ. Slide phải có một bảng "MoMo đã có / Thủ quỹ AI thêm" như §2.1, nói thẳng. Nhắc định kỳ hiện tại là **nhắc chung do chủ quỹ đặt**; của mình là **nghĩa vụ từng người + nhắc riêng + dừng khi đủ + giọng theo dịp**.

### D2. Có khóa chi tiêu bằng biểu quyết không?
- **Ủng hộ:** "một khoản chi mập mờ là cả nhóm nghi ngờ" là nỗi đau gốc. Hiện tại chủ quỹ toàn quyền rút và chuyển **[KĐ]**, nên lời hứa minh bạch chỉ là lời hứa.
- **Phản đối:** khóa làm chậm việc gấp (đặt cọc khách sạn hết phòng). Chủ quỹ có thể thấy bị nghi ngờ. Về pháp lý, tiền góp qua QR được mô tả là chuyển vào quỹ *của chủ quỹ* **[KĐ: điều khoản QR]**, nên quỹ vẫn là tài sản đứng tên chủ quỹ.
- **Kết luận:** **chế độ "Quỹ minh bạch" chủ quỹ tự bật lúc tạo quỹ**, không bắt buộc. Khi bật: khoản chi và rút trên ngưỡng phải qua biểu quyết; tắt chế độ cũng phải qua biểu quyết. Thành viên thấy huy hiệu "Quỹ minh bạch". Chủ quỹ muốn được tin thì bật; không bật thì vẫn có hóa đơn và báo cáo. Có lối thoát gấp: chủ quỹ chi gấp được một khoản, nhưng phải có hóa đơn ngay và nhóm có quyền phản đối sau (§6.4).

### D3. Có nêu tên người chưa đóng trước nhóm không?
- **Ủng hộ:** áp lực xã hội làm người ta đóng nhanh hơn **[SL]**.
- **Phản đối:** đi ngược đúng lời hứa "không ai mất lòng". Người đang khó khăn bị lộ. Luật Bảo vệ dữ liệu cá nhân 2025 có hiệu lực từ 01/01/2026 **[KĐ]**; công khai tình trạng tài chính của một người mà không cần thiết là rủi ro **[SL]**.
- **Kết luận:** **không nêu tên.** Nhóm thấy tiến độ ("8/10 người") và danh sách **đã đóng**. Chủ quỹ thấy đủ. Áp lực đến từ nhắc riêng, không từ bêu tên.

### D4. Có gợi ý vay / Ví Trả Sau không?
- **Ủng hộ:** giữ quỹ đủ tiền; người đang kẹt có lối ra mà không ai biết; tạo giao dịch tín dụng cho MoMo.
- **Phản đối:** gợi ý vay cho người đang khó khăn để trả tiền chơi là **rủi ro đạo đức và hình ảnh**. Ví Trả Sau không miễn phí khi chuyển trả góp (một trang của MoMo ghi 3%/tháng trên số tiền chuyển đổi **[KĐ: cần xác nhận còn hiệu lực]**). Người dùng đã phàn nàn về việc bị quảng cáo vay liên tục trong ví **[KĐ: theo báo]**. Giám khảo sẽ hỏi chuyện này.
- **Kết luận:** **không bao giờ chủ động mời vay.** Chỉ khi thành viên tự bấm "Tôi cần thêm thời gian", agent mới đưa ra các lựa chọn theo thứ tự: (1) **dời hạn**, miễn phí; (2) **góp một phần trước**; (3) Ví Trả Sau, **có ghi rõ phí và kỳ trả**. Không áp dụng cho quỹ phúng viếng. Không gợi ý quá 1 lần mỗi kỳ. Thước đo thành công **không phải** số khoản vay, mà là số người không bị trễ hạn.

### D5. Cân bằng chuyến đi: qua quỹ hay chuyển thẳng cho nhau?
- **Ủng hộ chuyển thẳng:** giống Splitwise, ít bước nếu quỹ đã hết tiền.
- **Ủng hộ qua quỹ:** có một chỗ ghi nhận, báo cáo khớp, tiền đi qua MoMo.
- **Kết luận:** **qua quỹ** là mặc định. Nếu quỹ đã bằng 0 và chỉ còn nợ giữa các thành viên, dùng thuật toán gộp nợ để ra ít giao dịch nhất (người dùng Splitwise đã quen) **[KĐ: tính năng Simplify debts]**, nhưng vẫn ghi vào báo cáo quỹ.

### D6. P0 là du lịch có đúng không?
- **Ủng hộ:** du lịch dùng **mọi** phần lõi (tích lũy nhiều kỳ, nhắc hằng tháng, chi trong chuyến, ứng trước, cân bằng). Tiền nằm lâu trong quỹ, sinh lời, đúng thứ MoMo muốn. Người trẻ Việt coi ngân sách là yếu tố chính khi đi du lịch (55% Gen Z) **[KĐ: khảo sát được trích trên Nhân Dân]**.
- **Phản đối:** ca dùng thường xuyên nhất có lẽ là quỹ một lần (cưới, quà) **[SL]**, và demo du lịch dài hơn.
- **Kết luận:** giữ P0 du lịch, nhưng **demo mở bằng quỹ cưới** (30 giây, ai cũng hiểu), rồi mới vào du lịch. Quỹ một lần là tập con của du lịch nên không tốn thêm việc.
- **Mạch demo du lịch:** tạo quỹ bằng một câu + cả nhóm bấm đồng ý giao kèo → tua 3 tháng, xe trên bản đồ chạy dần tới điểm đến → một người đòi rút, agent áp giao kèo → trong chuyến, giám khảo quét QR quán trả từ quỹ → chụp bill hải sản, chia theo món → chốt sổ, hiện Trip Wrapped. Mỗi cảnh có một khoảnh khắc "à" riêng.

### D7. Agent được tự làm tới đâu?
- **Kết luận:** agent **tự làm** việc không đổi tiền và đã được người dùng đồng ý (nhắc theo lịch, khớp tiền có mã đúng, cảnh báo, báo cáo). Mọi việc làm thay đổi tiền phải có người bấm xác nhận. Danh sách đầy đủ ở §10.

### D8. Ràng buộc hạn mức của Quỹ hiện tại
- Trang Quỹ của MoMo ghi: chủ quỹ tạo **tối đa 2 quỹ cùng lúc**, số dư **tối đa 25 triệu/quỹ** **[KĐ: trang FAQ không ghi ngày; một bài 01/2025 ghi số khác, cần xác nhận]**.
- **Hệ quả:** một người vừa có quỹ du lịch, quỹ gia đình, quỹ sinh nhật sẽ vượt 2 quỹ. Chuyến 10 người × 5 triệu = 50 triệu vượt 25 triệu/quỹ.
- **Kết luận:** thiết kế **tôn trọng hạn mức hiện tại**: agent cảnh báo khi mục tiêu vượt trần và đề xuất **chi dần** (đặt cọc sớm để số dư không chạm trần). Slide ghi rõ: nâng trần là đề xuất cho MoMo, không phải giả định của sản phẩm.

### D9. Giao kèo chống bùng kèo: có quá gắt không?
- **Ủng hộ:** kèo du lịch nhóm hay chết vì có người hứa rồi bùng, hoặc góp vài tháng rồi rút **[SL: trải nghiệm phổ biến, chưa có số liệu; đưa vào khảo sát V5]**. Khi đó ai đứng ra đòi phần cọc người đó gây ra thì người đó mất lòng. Không app chia tiền nào đã đọc ở §2.2 có tính năng này **[KĐ: không được nhắc tới]**.
- **Phản đối:** "phạt bạn bè" nghe nặng nề; người rút vì lý do chính đáng (ốm, mất việc) bị thiệt.
- **Kết luận:** giao kèo **nhóm tự bật**, luật **ghi rõ và bấm đồng ý từ đầu**, không đặt ra sau. Mức mất **chỉ bằng phần thiệt hại thật** (cọc không hoàn lại của phần người đó), không có tiền phạt. Có người thay thì không mất gì. Agent chỉ áp đúng điều đã ký, không tự đặt thêm. Chi tiết §7.3.

### D10. Cho thành viên quẹt chung từ quỹ: có an toàn không?
- **Ủng hộ:** hết cảnh một người ứng trước rồi cả nhóm nợ. Giao dịch MoMo tự có biên nhận, nên không phải chụp hóa đơn. MoMo được thêm giao dịch tại điểm bán. Đây là bước kế tiếp tự nhiên của tính năng "thanh toán từ quỹ" MoMo đã mở cho chủ quỹ **[KĐ: hiện chỉ chủ quỹ được dùng quỹ làm nguồn tiền]**.
- **Phản đối:** tiền quỹ đứng tên chủ quỹ **[KĐ]**, nên giao quyền chi cho người khác là **đề xuất cho MoMo**, chưa có thật. Thành viên có thể tiêu quá tay hoặc trả cho việc riêng.
- **Kết luận:** làm, kèm bốn chốt chặn: (1) chỉ trả cho **điểm bán** qua QR, không chuyển tiền cá nhân, không rút; (2) **hạn mức mỗi người mỗi ngày**; (3) mọi giao dịch hiện ngay trong nhóm; (4) chỉ bật trong pha "Đang đi" và chỉ khi Quỹ minh bạch đang bật. Slide nói rõ đây là đề xuất mở rộng quyền chi của Quỹ. Chi tiết §7.6.

### D11. Chia theo món có cần không, hay chia đều là đủ?
- **Ủng hộ:** bữa ăn là chỗ hay lệch nhất (người không uống bia, người ăn chay). Chia đều làm người ăn ít thiệt và ngại nói. Đây là chỗ AI đọc ảnh hiện rõ nhất trong demo.
- **Phản đối:** đọc sai món; bắt cả nhóm tick từng món thì phiền.
- **Kết luận:** **chia đều vẫn là mặc định**. Chia theo món là lựa chọn khi ghi khoản ăn uống. Tổng các món phải khớp tổng trên bill thì mới chốt. Ai không tick trong 12h thì phần món còn lại chia đều cho những người chưa tick. Chi tiết §7.6.

---

## 5. Vai trò và khái niệm

| Vai trò | Được làm |
|---|---|
| **Chủ quỹ** | Mọi thao tác: đặt mức góp, ghi tiền mặt, tạo khoản chi, bật Quỹ minh bạch, tất toán. Thấy chi tiết ai chưa đóng |
| **Đồng quản lý** ⚙ (tối đa 2) | Như chủ quỹ, trừ tất toán và xóa thành viên |
| **Thành viên** | Góp, xem bảng thu chi, bỏ phiếu, ghi khoản ứng trước (quỹ du lịch), nhắn riêng với agent |
| **Người được tặng** | Không thấy quỹ cho tới khi trao quà |
| **Người góp ngoài MoMo** | Góp qua QR ngân hàng, không có quyền bỏ phiếu cho tới khi có tài khoản MoMo **[SL: cần biết MoMo nhận diện họ thế nào, CXN]** |

| Khái niệm | Nghĩa |
|---|---|
| **Kỳ góp** | Một lần thu. Quỹ một lần có 1 kỳ, quỹ du lịch/gia đình có 1 kỳ mỗi tháng |
| **Nghĩa vụ** | Số tiền một người phải góp trong một kỳ, có hạn |
| **Khoản góp** | Tiền thực nhận, từ ví, QR ngân hàng hoặc tiền mặt |
| **Tín dụng thành viên** | Tiền đã đưa vượt nghĩa vụ (dư, trùng, ứng trước). Trừ vào kỳ sau hoặc hoàn khi tất toán |
| **Người hưởng** | Những người được tính chia cho một khoản chi |
| **Phần chịu** | Tổng phần mỗi người phải gánh trong các khoản chi |
| **Tất toán** | Đóng quỹ: cân bằng, hoàn dư, gửi báo cáo cuối |

---

## 6. Quy tắc lõi (mọi loại quỹ)

### 6.1 Vòng đời
`nháp` → (chủ quỹ xác nhận) → `đang thu` → `đang chi` → `tất toán` → `đóng`. Hủy khi chưa có khoản chi: hoàn 100% đúng số từng người đã góp. Đã chi thì không hủy, chỉ tất toán.

### 6.2 Tạo quỹ bằng lời
Ví dụ: *"Góp quà cưới Minh, cả phòng mỗi người 500k, hạn thứ 6"*.

| Thông tin | Nếu thiếu |
|---|---|
| Mục đích, loại quỹ, dịp | Agent suy từ câu ("cưới" → một lần, giọng vui); không chắc thì hỏi |
| Thành viên | Agent hỏi "cả phòng" là nhóm nào |
| Cách tính mức góp: mỗi người X / tổng Y chia đều (làm tròn lên 1.000đ) / tùy tâm | Agent hỏi |
| Hạn | 7 ngày ⚙ |
| Người được tặng | Có tên trong câu và thuộc nhóm → loại khỏi danh sách góp, ẩn quỹ với họ (agent hỏi xác nhận) |
| Quỹ minh bạch | Hỏi chủ quỹ có bật không (D2) |

Agent hỏi tối đa 2 câu, phần còn lại dùng mặc định và hiện rõ trên **thẻ xác nhận**. Không tạo quỹ khi chưa bấm xác nhận. Sau khi tạo: agent soạn tin mời kèm link và QR để chủ quỹ **chia sẻ vào nhóm chat** (Zalo, Messenger…). Agent không tự đăng vào Zalo **[SL: không có quyền truy cập nhóm Zalo; CXN]**.

### 6.3 Góp tiền và đối soát
Mỗi người có **mã góp riêng** mỗi kỳ, nằm trong QR và nội dung chuyển khoản. (Cần MoMo sinh được QR có nội dung riêng cho từng người **[CXN]**.)

**Thứ tự khớp:** (1) mã đúng → khớp ngay; (2) không có mã → agent đoán theo tên người chuyển, nội dung, số tiền; chắc chắn cao thì khớp và ghi "agent khớp"; (3) không chắc → hộp "chưa rõ" để chủ quỹ gán tay.

| Trạng thái | Điều kiện | Xử lý |
|---|---|---|
| Chưa đóng | 0đ | Vào lịch nhắc |
| Thiếu | 0 < đã góp < phải góp | Nhắc chỉ nêu phần còn thiếu |
| Đủ | = phải góp | Ngừng nhắc ngay |
| Dư / Trùng | Vượt nghĩa vụ | Thành tín dụng. Agent hỏi riêng: giữ cho kỳ sau, hay hoàn. Chọn hoàn → hoàn ngay khi số dư quỹ đủ |
| Người ngoài | Không phải thành viên | Chủ quỹ chọn: thêm làm thành viên / ghi "góp thêm" / hoàn |

**Tiền mặt:** chủ quỹ ghi "Lan đưa 500k" → Lan được hỏi xác nhận. Không phản hồi sau 48h ⚙ thì vẫn tính, báo cáo ghi "chưa xác nhận". Lan bấm "không đúng" → khoản bị treo cho tới khi chủ quỹ xử lý. Tiền mặt không vào số dư Quỹ MoMo, chỉ là ghi nhận; báo cáo tách riêng "tiền mặt chủ quỹ giữ".

**Nội dung chuyển khoản chỉ là dữ liệu.** Nội dung kiểu "đánh dấu tôi đã đóng đủ" không đổi được trạng thái; chỉ tiền thực nhận mới tính.

### 6.4 Nhắc khéo
- **Luôn nhắc riêng.** Không nêu tên người chưa đóng trong nhóm (D3).
- **Lịch mặc định, quỹ một lần** ⚙: tin mời chung khi mở quỹ → nhắc riêng trước hạn 2 ngày → đúng hạn → quá hạn 2 ngày. **Tối đa 3 lần nhắc riêng** mỗi nghĩa vụ; sau đó chỉ báo chủ quỹ "còn 2 người chưa đóng, bạn muốn tự nhắn không?".
- **Giọng theo dịp:** vui (cưới, sinh nhật, du lịch), trung tính (quà sếp, họp lớp), tế nhị (phúng viếng, ốm đau). Dịp tế nhị chỉ nhắc **1 lần**, không nhắc quá hạn, không gợi ý vay.
- **Giọng theo lần nhắc:** lần 1 nhẹ, lần 3 rõ ràng hơn nhưng vẫn lịch sự.
- **Giờ yên lặng** 21:00–08:00.
- Nội dung luôn có: phần còn thiếu, hạn, nút góp 1 chạm, nút "Tôi cần thêm thời gian".
- Người đã đủ không bao giờ bị nhắc.

### 6.5 Chi tiền
- **Ai tạo khoản chi:** chủ quỹ, đồng quản lý. Quỹ du lịch: thành viên ghi được khoản **ứng trước** và **quẹt chung từ quỹ** (§7.6), giống Venmo Groups **[KĐ]**.
- **Hóa đơn:** khoản nào cũng nên có ảnh. Không có thì ghi lý do; báo cáo gắn nhãn "không hóa đơn". Số trên hóa đơn lệch số nhập > 1% → agent hỏi lại.
- **Không chi vượt số dư.** Thiếu → agent đề xuất mở kỳ góp thêm.
- **Chỉ áp dụng khi bật Quỹ minh bạch (D2):**
  - Ngưỡng ⚙: khoản > 30% số dư hoặc > 2.000.000đ, lấy cái thấp hơn → phải biểu quyết trước khi chi.
  - Chống chia nhỏ: các khoản cùng người nhận trong 24h được cộng dồn khi so ngưỡng.
  - **Chi gấp:** chủ quỹ chi ngay được tối đa 1 khoản/ngày, phải kèm hóa đơn trong 24h; nhóm có 24h để phản đối. Quá bán phản đối → khoản đó chuyển thành **ứng trước của chủ quỹ** (quỹ không chịu), chủ quỹ phải hoàn lại quỹ.
  - Rút tiền về ví chủ quỹ cũng tính là khoản chi.

**Biểu quyết:**

| Mục | Quy tắc |
|---|---|
| Ai được bầu | Thành viên MoMo đã góp ít nhất một phần. Người được tặng không bầu |
| Hạn | 24h ⚙; khi đang du lịch có thể chọn 1h |
| Thông qua / bác sớm | Khi Đồng ý (hoặc Không) > 50% số người có quyền bầu |
| Hết hạn | Đồng ý > Không **và** có ít nhất 1/3 số người bỏ phiếu → thông qua; ngược lại → bác |
| Người đề xuất | Được bầu, nhưng một mình phiếu của họ không đủ thông qua |

### 6.6 Báo cáo
- Gửi khi tất toán, cuối mỗi tháng (quỹ nhiều kỳ), hoặc khi có người hỏi.
- Gồm: thu theo nguồn (ví / QR / tiền mặt); từng khoản chi kèm hóa đơn và kết quả biểu quyết; tiền lãi Túi Thần Tài nếu có; số dư; phần đã góp, phần chịu và chênh lệch của từng người; danh sách "chưa xác nhận", "không hóa đơn", "điều chỉnh".
- Agent viết 2–3 câu tóm tắt. **Mọi con số do hệ thống tính.** Agent không viết số nào không có trong dữ liệu.

### 6.7 Tất toán
- **Khi nào:** chủ quỹ bấm; hoặc agent gợi ý khi quá hạn 7 ngày mà quỹ không có hoạt động.
- **Thứ tự trả:** (1) hoàn tín dụng thành viên (dư, trùng, ứng trước); (2) chia tiền dư.
- **Tiền dư** (mặc định theo tỷ lệ đã góp):
  1. Hoàn theo tỷ lệ đã góp.
  2. Hoàn chia đều.
  3. Chuyển sang quỹ sau: ai không đồng ý thì rút phần mình trong 48h, phần còn lại chuyển.
  4. Giữ lại (quỹ gia đình, sinh nhật).
- **Tiền lãi** chia cùng tiền dư theo cùng quy tắc. MoMo đã khấu trừ thuế thu nhập cá nhân 4% trên tiền lãi **[KĐ: theo trang điều khoản sinh lời]**.
- Làm tròn xuống 1.000đ; phần lẻ cộng vào phần của chủ quỹ, ghi rõ trong báo cáo.

**Ví dụ quỹ cưới.** 10 người, mỗi người 500k, Minh là người được tặng → 9 người góp, mục tiêu 4.500.000đ.
- 6 người góp đúng qua QR. Hà góp 300k (thiếu 200k). Tú góp 500k hai lần (trùng 500k). Khang chưa góp.
- Hà được nhắc "còn 200k". Khang được nhắc riêng. Tú chọn hoàn → hoàn 500k. Khang đưa 500k tiền mặt, xác nhận.
- Quỹ minh bạch bật. Quà 4.200.000đ > ngưỡng (30% của 4.300.000 = 1.290.000) → biểu quyết → 6/9 đồng ý, thông qua sớm → chi.
- Hà góp nốt 200k. Thu 4.500.000, chi 4.200.000, dư 300.000 → mỗi người 33.333đ → làm tròn 33.000đ, phần lẻ 3.000đ vào phần của chủ quỹ.

---

## 7. P0: Du lịch

### 7.1 Các pha

| Pha | Bắt đầu | Kết thúc |
|---|---|---|
| **Tích lũy** | "Cả nhóm đi biển tháng 6, mỗi tháng góp 1tr" | Chủ quỹ mở chọn điểm đến, hoặc tự mở khi còn ≤ 2 tháng ⚙ |
| **Chọn điểm đến** | | Biểu quyết xong |
| **Lên kế hoạch** | Có điểm đến | Nhóm chốt kế hoạch và ngân sách |
| **Bù thiếu** | Ngân sách > dự kiến tích được | Đã bù đủ, hoặc nhóm cắt bớt kế hoạch |
| **Sẵn sàng** | Đủ tiền | Ngày đi |
| **Đang đi** | Ngày đi | Ngày về |
| **Cân bằng** | Ngày về | Đã hoàn/thu đủ, đã gửi báo cáo |

Chủ quỹ bỏ qua được pha (đã biết điểm đến → bỏ "Chọn điểm đến").

### 7.2 Tích lũy
- **Mức góp tháng** = mục tiêu mỗi người ÷ số tháng còn lại, làm tròn lên 10.000đ; hoặc nhóm tự đặt.
- **Ngày góp** ⚙: ngày 5 hằng tháng. Nhắc riêng trước 2 ngày, đúng ngày, quá 3 ngày (tối đa 3 lần/kỳ).
- **Sinh lời:** bật Túi Thần Tài mặc định cho quỹ du lịch (4%/năm **[KĐ, tháng 07/2025]**). Đây là lý do để giữ tiền chung ở MoMo thay vì mỗi người tự giữ.
- **Theo dõi lộ trình:** số đã tích dưới 80% ⚙ số lẽ ra phải có → báo nhóm "quỹ đang chậm X so với kế hoạch" (không nêu tên), nhắc riêng người còn nợ.
- **Bản đồ hành trình:** tiến độ hiện thành chiếc xe đi từ nơi xuất phát tới điểm đến (chưa chọn điểm đến thì là một "điểm đến bí ẩn"). Vị trí xe = số đã tích ÷ mục tiêu. Mỗi kỳ góp xe chạy thêm một đoạn; tới kỳ mà còn người chưa góp thì xe "đang chờ ở trạm dừng", **không nêu tên ai**. Chia sẻ được thành ảnh vào nhóm chat.
- **Cảnh báo trần:** mục tiêu tổng > trần mỗi quỹ (D8) → agent báo ngay khi tạo, đề xuất đặt cọc sớm.
- **Vào muộn:** góp bù các kỳ đã qua, một lần hoặc chia vào các kỳ còn lại.
- **Rút trước chuyến:** theo giao kèo (§7.3). Không bật giao kèo thì: hoàn số đã góp, trừ phần của họ trong các khoản cọc không lấy lại được; có người thay thì người thay mua lại phần đó.

### 7.3 Giao kèo (D9)
- **Khi nào:** lúc tạo quỹ du lịch, agent hỏi có bật giao kèo không. Bật thì agent soạn giao kèo ngắn từ thông tin quỹ, **mỗi thành viên bấm đồng ý**. Người chưa đồng ý vẫn góp được nhưng có nhãn "chưa vào kèo" chỉ chủ quỹ thấy.
- **Nội dung (điền từ thông tin quỹ, không do agent tự nghĩ ra):** mức góp và ngày góp; hạn chốt tiền; ngày đi dự kiến; luật rút; luật trễ góp; cách sửa giao kèo.
- **Luật rút:**

| Thời điểm rút | Được hoàn |
|---|---|
| Trước khi quỹ đặt cọc bất kỳ khoản nào | 100% số đã góp |
| Sau khi đặt cọc | Số đã góp − phần của người đó trong các khoản cọc **không hoàn lại được** |
| Có người thay vào (nhóm đồng ý) | 100%, người thay góp bù đúng phần đó |
| Sau hạn chốt tiền | Như "sau khi đặt cọc", cộng thêm phần của họ trong các khoản đã trả không hoàn lại |

  Không có khoản phạt nào ngoài thiệt hại thật. Phần cọc mất của người rút **ở lại quỹ** cho những người còn lại, không ai hưởng riêng.
- **Luật trễ góp:** trễ 1 kỳ → nhắc riêng như thường. Trễ 2 kỳ liên tiếp → agent hỏi riêng "bạn còn đi không?", kèm luồng "cần thêm thời gian" (§8.3). Agent **không** tự đưa ai ra khỏi kèo.
- **Sửa giao kèo:** cần 2/3 ⚙ thành viên đã vào kèo đồng ý. Luật mới chỉ áp cho các sự việc sau khi sửa.
- **Lúc có người muốn rút:** agent tính số được hoàn theo đúng bảng trên, trình cho người rút và chủ quỹ, rồi thông báo nhóm "Lan đã rút khỏi chuyến" (không nêu lý do). Người rút phải bấm xác nhận số tiền.

### 7.4 Chọn điểm đến
- Agent đề xuất **3 lựa chọn** vừa ngân sách mỗi người (lệch tối đa ±20%), tính theo số người, số ngày, mùa, nơi xuất phát, sở thích nhóm đã nói.
- Mỗi lựa chọn: chi phí ước tính mỗi người theo hạng mục (đi lại, ở, ăn, chơi) và một câu lý do. **Giá là ước tính của agent, ghi rõ là ước tính**, không phải báo giá.
- Thành viên thêm được lựa chọn. Mỗi người 1 phiếu, hạn 48h ⚙. Hòa → chủ quỹ chọn.

### 7.5 Kế hoạch, thiếu tiền, ngưỡng
- Kế hoạch theo ngày + **ngân sách theo hạng mục** + **dự phòng 10%** ⚙.
- **Hạn chốt tiền:** 14 ngày ⚙ trước ngày đi (kịp đặt cọc).
- **Dự kiến tích được** = số dư + tổng các kỳ còn lại tới hạn chốt.
- **Thiếu** = Ngân sách − Dự kiến. Nếu > 0, agent đưa 3 phương án để nhóm biểu quyết: (1) tăng mức góp các kỳ còn lại; (2) bù một lần, mỗi người Thiếu ÷ số người; (3) cắt bớt kế hoạch (agent chỉ ra hạng mục cắt được).
- **Dư dự kiến** → giảm kỳ cuối, hoặc nâng kế hoạch; nhóm chọn.
- Người không bù kịp → luồng "cần thêm thời gian" (§8.3), không bị nhắc công khai.

### 7.6 Đang đi
- Chi từ quỹ theo §6.5, biểu quyết nhanh 1h.
- **Quẹt chung từ quỹ (D10):**
  - Chỉ trong pha "Đang đi", chỉ khi Quỹ minh bạch bật, chủ quỹ bật cho từng thành viên.
  - Thành viên quét QR **điểm bán**, chọn nguồn tiền là quỹ. Không dùng được để chuyển tiền cá nhân hay rút.
  - **Hạn mức mỗi người mỗi ngày** ⚙, mặc định = ngân sách sống hôm đó (dưới đây). Vượt hạn mức → cần một thành viên khác bấm duyệt.
  - Mỗi giao dịch hiện ngay trong nhóm. Người hưởng mặc định cả nhóm; người quẹt sửa được trong 2h ⚙ (ví dụ chỉ 3 người đi lặn).
  - Giao dịch MoMo là biên nhận, không cần chụp hóa đơn.
- **Ngân sách sống:** mỗi sáng agent báo "hôm nay mỗi người còn tiêu được X". X = (ngân sách còn lại của các hạng mục chi tại chỗ ÷ số ngày còn lại) ÷ số người, làm tròn xuống 10.000đ. Tiêu ít hôm nay thì phần dư dồn sang ngày sau.
- **Chia theo món (D11):** khi ghi khoản ăn uống, chọn "chia theo món" → chụp bill → agent đọc từng món và giá → mỗi người tick món mình dùng trong nhóm chat (món chung thì nhiều người tick).
  - Thuế, phí phục vụ, giảm giá chia theo tỷ lệ tiền món của từng người.
  - Món không ai tick → chia đều cho cả bàn.
  - Tổng các món đã đọc phải khớp tổng trên bill (lệch ≤ 1.000đ) thì mới chốt; không khớp → yêu cầu sửa tay.
  - Ai không tick trong 12h ⚙ → phần còn lại chia đều cho người chưa tick.
- **Ghi chi bằng một câu** (làm nếu còn thời gian): ai cũng nhắn được "taxi 300k, Bình trả, 4 người đi" → agent đưa thẻ xác nhận (số tiền, người trả, người hưởng) → bấm xác nhận mới ghi. Câu mơ hồ ("mấy người") thì agent hỏi lại.
- **Ứng trước:** thành viên tự trả (tiền mặt, quán không nhận MoMo), ghi lại kèm hóa đơn. Người hưởng mặc định là cả nhóm, chọn lại được (ví dụ chỉ 3 người đi lặn). Khoản ứng trên ngưỡng → nhóm có 24h để phản đối.
- **Phát hiện trùng:** hai người ghi cùng một hóa đơn (cùng nơi bán, số tiền, thời gian gần nhau) → agent hỏi lại.
- **Cảnh báo:** tổng chi đạt 80% ⚙ ngân sách → báo nhóm. Một hạng mục vượt 100% → báo, kèm hạng mục còn dư.
- Hết tiền giữa chuyến → mở kỳ góp gấp.

### 7.7 Cân bằng
Với mỗi thành viên:
- **Đã bỏ ra** = đã góp vào quỹ + đã ứng trước.
- **Phần chịu** = với mỗi khoản chi, chia đều cho người hưởng khoản đó; cộng lại.
- **Chênh lệch** = Đã bỏ ra − Phần chịu. Dương: được nhận. Âm: phải trả thêm.
- **Bất biến:** tổng chênh lệch cả nhóm = số dư quỹ còn lại (chưa tính lãi; lãi chia sau theo §6.7).

Cách trả (D5): người âm chuyển vào quỹ → quỹ hoàn cho người dương.

**Ví dụ.** 5 người An, Bình, Chi, Dũng, Én; mỗi người góp 4tr (4 tháng) + bù 800k = 4,8tr; quỹ 24tr (dưới trần 25tr). Chi bù 800k bằng Ví Trả Sau, nhóm không biết.

| Khoản | Số tiền | Ai trả | Người hưởng |
|---|---|---|---|
| Vé, khách sạn, ăn uống | 21.000.000 | Quỹ | Cả 5 |
| Taxi | 1.000.000 | An ứng | Cả 5 |
| Lặn biển | 1.500.000 | Bình ứng | An, Bình, Chi |

Số dư quỹ: 24 − 21 = 3.000.000.

| | Đã bỏ ra | Phần chịu | Chênh lệch | Kết quả |
|---|---|---|---|---|
| An | 5.800.000 | 4.400.000 + 500.000 = 4.900.000 | +900.000 | Nhận 900k |
| Bình | 6.300.000 | 4.900.000 | +1.400.000 | Nhận 1,4tr |
| Chi | 4.800.000 | 4.900.000 | −100.000 | Trả 100k vào quỹ |
| Dũng | 4.800.000 | 4.400.000 | +400.000 | Nhận 400k |
| Én | 4.800.000 | 4.400.000 | +400.000 | Nhận 400k |
| **Tổng** | 26.500.000 | 23.500.000 | **+3.000.000** | = số dư quỹ ✓ |

### 7.8 Báo cáo chuyến đi và Trip Wrapped
- **Báo cáo:** như §6.6, thêm: ngân sách so với thực chi theo hạng mục; ai ứng trước bao nhiêu; bảng cân bằng.
- **Trip Wrapped:** một thẻ tổng kết chia sẻ được, gồm: tổng chi, chi trung bình mỗi người mỗi ngày, khoản lớn nhất, hạng mục tốn nhất, ai ứng trước nhiều nhất, số ngày tích lũy, tiền lãi quỹ đã sinh ra, ngân sách so với thực chi.
  - **Mọi con số lấy từ báo cáo**, agent chỉ viết câu dẫn vui.
  - Tiền lãi ghi **đúng số thật**, không thổi phồng. Ví dụ quỹ 5 người tích dần tới 24 triệu trong 4 tháng ở 4%/năm: lãi chỉ khoảng vài chục tới trăm nghìn (số dư thấp ở các tháng đầu) **[SL: ước tính tay, số thật do hệ thống tính]**.
  - Không đưa lên thẻ thông tin riêng: ai rút khỏi kèo, ai dời hạn, ai dùng Ví Trả Sau.
  - Cuối thẻ có nút "Chuyến sau đi đâu?": chuyển tiền dư sang quỹ mới, giữ nguyên nhóm và giao kèo (người nào không muốn thì rút phần mình, §6.7).

---

## 8. P1

### 8.1 Gia đình
- Quỹ liên tục, mỗi tháng một kỳ. Mức góp cố định mỗi người hoặc theo tỷ lệ ⚙.
- **Hóa đơn định kỳ** (điện, nước, internet): chủ quỹ bật từng loại và đặt **trần** cho từng loại. Trong trần và không bất thường → agent trả từ quỹ, báo nhóm. Vượt trần hoặc cao hơn 30% so với trung bình 3 tháng → hỏi chủ quỹ trước, kèm so sánh. Quỹ không đủ → mở kỳ góp bổ sung.
- **Báo cáo tháng:** ai góp bao nhiêu; chi theo hạng mục; nếu khoản chi có gắn người dùng (học phí con, xăng xe bố) thì thêm "mỗi người dùng bao nhiêu".
- Ghi chú: hạn mức giao dịch ví cá nhân theo Thông tư 40/2024 là 100 triệu/tháng; Thông tư 41/2025 được báo chí đưa tin nâng lên tới 300 triệu/tháng khi thanh toán dịch vụ thiết yếu như điện, nước **[KĐ: theo báo; phạm vi chưa thống nhất, CXN]**. Quỹ gia đình nằm trong nhóm này.

### 8.2 Sinh nhật nhóm
- Nhóm lưu ngày sinh. Trước mỗi sinh nhật 10 ngày ⚙, agent tự mở kỳ góp.
- Người có sinh nhật miễn góp và không thấy kỳ góp đó.
- Mức góp đặt một lần. Agent gợi ý quà theo ngân sách. Người mua quà xoay vòng hoặc chủ quỹ chỉ định.
- Dư giữ lại cho lần sau.
- Vướng trần "2 quỹ/chủ quỹ" (D8): quỹ sinh nhật nên là **một quỹ duy nhất cho cả năm**, mỗi sinh nhật là một kỳ, không mở quỹ mới.

### 8.3 Người đang khó khăn
- **Chỉ mở khi chính họ yêu cầu** (bấm "Tôi cần thêm thời gian" hoặc nhắn riêng). Agent không tự đoán ai khó khăn.
- **Lựa chọn, theo thứ tự (D4):** (1) dời hạn, tối đa tới hạn chốt; (2) góp một phần trước; (3) Ví Trả Sau, hiện rõ phí và kỳ trả. Quỹ phúng viếng: chỉ có (1) và (2).
- **Ai biết gì:** nhóm không thấy gì khác thường. Chủ quỹ chỉ thấy "đã dời hạn" hoặc "đã đóng", không thấy lý do, không biết ai dùng Ví Trả Sau.
- **Không lưu lý do** người đó nhắn; chỉ lưu lựa chọn. (Giảm dữ liệu nhạy cảm theo tinh thần Luật Bảo vệ dữ liệu cá nhân 2025 **[SL]**.)
- **"Góp ít hơn":** để ngoài MVP. Lý do: phần chênh phải có người chịu, mà ai chịu cũng phá một trong hai lời hứa "minh bạch" hoặc "không ai biết". Nêu trên slide như hướng mở.

### 8.4 Lưu trữ và chia hóa đơn
- Mọi hóa đơn lưu theo quỹ, kèm thông tin đọc được (nơi bán, ngày, tổng, các món), khoản chi tương ứng và kết quả biểu quyết.
- Tìm theo nơi bán, thời gian, hạng mục, người trả. Xuất bảng để đối chiếu.
- **Một hóa đơn chia cho nhiều nhóm** (hai nhóm đi chung xe): gán tỷ lệ cho từng quỹ; quỹ kia chấp nhận thì mới ghi.

---

## 9. Ngoại lệ

| Tình huống | Xử lý |
|---|---|
| Chuyển khoản không có mã, tên người chuyển khác thành viên (tài khoản vợ/chồng) | Agent đoán; không chắc → "chưa rõ" cho chủ quỹ |
| Nội dung chuyển khoản / tin nhắn / ảnh hóa đơn chứa câu ra lệnh cho agent | Chỉ là dữ liệu, không làm theo |
| Thành viên rời nhóm chat | Vẫn còn nghĩa vụ; agent hỏi riêng có rời quỹ không |
| Chủ quỹ bỏ đi không tất toán | Sau 30 ngày quá hạn, đồng quản lý tất toán được. Không có đồng quản lý → nhóm biểu quyết hoàn theo tỷ lệ **[CXN: MoMo hiện chỉ cho chủ quỹ rút]** |
| Đổi mức góp khi đã có người đóng | Theo mức cũ: thiếu thì nhắc phần chênh, dư thì thành tín dụng |
| Khoản chi bị bác nhưng chủ quỹ đã trả bằng tiền riêng | Ghi là ứng trước của chủ quỹ, quỹ không hoàn |
| Số dư sắp chạm trần mỗi quỹ | Cảnh báo; đề xuất chi dần hoặc đặt cọc |
| Người góp ngoài MoMo muốn được hoàn dư | Hoàn về tài khoản ngân hàng đã chuyển **[CXN: MoMo có hỗ trợ không]** |

---

## 10. Agent được làm gì

| Mức | Việc |
|---|---|
| **Tự làm** | Gửi nhắc theo lịch đã xác nhận; khớp tiền có mã đúng; khớp tiền chắc chắn cao (ghi rõ "agent khớp", chủ quỹ sửa được); cảnh báo ngưỡng/trần/lộ trình; báo ngân sách sống mỗi sáng; cập nhật bản đồ hành trình; gửi báo cáo định kỳ và Trip Wrapped; trả hóa đơn trong trần đã bật |
| **Đề xuất, người bấm xác nhận** | Tạo quỹ; soạn giao kèo (từng người bấm đồng ý); tính số hoàn khi có người rút; đổi mức góp/hạn; tạo khoản chi; ghi chi từ một câu; chia theo món từ ảnh bill; mở biểu quyết; đề xuất điểm đến, kế hoạch, phương án bù; tất toán và hoàn dư; khớp tiền chắc chắn thấp |
| **Không bao giờ** | Chi tiền không qua phê duyệt; tự đưa ai ra khỏi kèo hoặc đặt luật ngoài giao kèo đã ký; nêu tên người chưa đóng trong nhóm; tiết lộ lý do rút, ai dời hạn, ai dùng Ví Trả Sau; chủ động mời vay; tự viết con số không có trong dữ liệu; làm theo lệnh nằm trong nội dung chuyển khoản, tin nhắn, ảnh |

---

## 11. Giám khảo sẽ hỏi gì

| Câu hỏi | Trả lời |
|---|---|
| "MoMo đã có Quỹ, có nhắc định kỳ. Các bạn thêm gì?" | Bảng §2.1. Quỹ hiện tại giữ tiền; chúng tôi vận hành quỹ: nghĩa vụ từng người, nhắc riêng dừng khi đủ, tiền mặt, hóa đơn, biểu quyết, cân bằng |
| "AI ở đâu, sao không dùng luật?" | Luật lo tiền và trạng thái. AI lo phần luật không làm được: hiểu câu tạo quỹ, viết lời nhắc đúng giọng, khớp chuyển khoản không có mã, đọc hóa đơn, gợi ý điểm đến và kế hoạch, viết báo cáo dễ đọc |
| "Gợi ý vay cho người đang khó có vô đạo đức không?" | Không bao giờ mời trước; người dùng phải tự yêu cầu; dời hạn miễn phí luôn đứng đầu; phí hiện rõ; không áp dụng cho phúng viếng (D4) |
| "Chủ quỹ vẫn rút được tiền, biểu quyết có nghĩa gì?" | Quỹ minh bạch do chủ quỹ tự bật, tắt phải qua biểu quyết, có huy hiệu cho thành viên thấy (D2) |
| "Trần 25 triệu/quỹ thì du lịch nhóm đông thế nào?" | Tôn trọng trần, cảnh báo sớm, chi dần; nâng trần là đề xuất cho MoMo (D8) |
| "MoMo được gì?" | Người dùng mới từ QR, tiền nằm lâu trong Túi Thần Tài, giao dịch chi từ quỹ (§3) |
| "Số liệu nỗi đau ở đâu?" | Khảo sát nhanh của đội (§2.3). Không dùng số tự đoán |
| "Giao kèo có phải phạt bạn bè không?" | Không có tiền phạt. Người rút chỉ chịu đúng phần cọc không hoàn lại do mình gây ra; có người thay thì không mất gì; luật do nhóm tự bật và ký từ đầu (D9) |
| "Cho thành viên quẹt tiền quỹ, lỡ ai tiêu bậy?" | Chỉ trả cho điểm bán, có hạn mức mỗi người mỗi ngày, vượt thì người khác duyệt, mọi giao dịch hiện ngay cho cả nhóm, chỉ bật khi đang đi (D10) |
| "Chia theo món đọc sai thì sao?" | Tổng phải khớp bill mới chốt, sửa tay được, mặc định vẫn là chia đều (D11) |

---

## 12. Việc phải xác nhận trước demo

| # | Việc | Hỏi ai / cách làm |
|---|---|---|
| V1 | Trần hiện tại: số quỹ mỗi chủ quỹ, số dư tối đa mỗi quỹ (2 quỹ / 25 triệu hay 10 quỹ / 100 triệu) | Mở app MoMo, xem điều khoản Quỹ |
| V2 | QR góp Quỹ có cho nội dung riêng từng người không; người ngoài MoMo góp được không | Thử trong app |
| V3 | Phí Ví Trả Sau hiện hành | Điều khoản trong app |
| V4 | Có được dùng tên "Quỹ MoMo" trong bài không, hay phải trình bày là ví mô phỏng | BTC |
| V5 | Khảo sát nhanh 30–50 người về việc thu tiền nhóm, **và về bùng kèo du lịch** (đã từng bị bùng chưa, ai chịu phần cọc, có muốn có giao kèo không) | Google Form, đội tự làm |
| V6 | Hiện thành viên (không phải chủ quỹ) có dùng quỹ làm nguồn thanh toán được không | Thử trong app. Nếu không: quẹt chung là đề xuất cho MoMo, demo bằng điểm bán mô phỏng |
| V7 | Đọc từng món trên bill thật (bill viết tay, bill in nhiệt mờ) đạt mức nào | Đội thử với 10–20 bill thật trước demo, ghi lại tỷ lệ đúng |

---

## 13. Nguồn

Tất cả đọc ngày 27/11/2026.

**MoMo Quỹ**
- [Trang Quỹ (FAQ, hạn mức 2 quỹ / 25 triệu)](https://www.momo.vn/quy-nhom)
- [Đổi tên thành "Quỹ", lãi 4%/năm (09/07/2025)](https://www.momo.vn/tin-tuc/thong-bao/quy-nhom-nay-la-quy-dung-chung-dung-rieng-deu-tien-7641)
- [Quản lý tiền chung minh bạch (25/04/2025)](https://www.momo.vn/tin-tuc/thong-bao/quan-ly-tien-chung-tien-loi-minh-bach-voi-quy-7423)
- [Chuyển tiền bằng Quỹ (08/11/2024)](https://www.momo.vn/tin-tuc/thong-bao/tu-nay-ban-co-the-chuyen-tien-bang-quy-nhom-6878)
- [Sinh lời cùng Quỹ](https://www.momo.vn/tin-tuc/khuyen-mai/sinh-loi-cung-quy-nhom-momo-6785)
- [Nâng cấp lên 10 quỹ, điều khoản sinh lời (08/01/2025)](https://www.momo.vn/tin-tuc/khuyen-mai/quy-nhom-momo-da-nang-cap-lam-chu-toi-10-quy-tich-7082)
- [Góp quỹ qua QR (11/12/2024)](https://www.momo.vn/tin-tuc/thong-bao/ra-mat-tinh-nang-gop-quy-nhom-qua-qr-nhan-tien-tu-7009)
- [Thưởng 20.000đ cho mỗi bạn mới (12/03/2025)](https://www.momo.vn/tin-tuc/thong-bao/thuong-khong-gioi-han-vao-quy-nhom-moi-ban-moi-7265)
- [MoMo 15 năm, hơn 30 triệu người dùng](https://daibieunhandan.vn/momo-ky-niem-15-nam-nguoi-khong-lo-fintech-viet-nam-dat-30-trieu-nguoi-dung-cong-nghe-ai-lam-chu-loi-van-hanh-10397472.html)
- [Phí Ví Trả Sau](https://www.momo.vn/blog/giai-dap-su-dung-vi-tra-sau-tren-momo-co-mat-phi-khong-c116dt1867), [Điều kiện Ví Trả Sau](https://www.momo.vn/blog/dieu-kien-mo-vi-tra-sau-la-gi-c116dt2575)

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
- [Hạn mức ví 100 triệu/tháng (Thông tư 40/2024)](https://luatvietnam.vn/tin-van-ban-moi/han-muc-giao-dich-qua-vi-dien-tu-ca-nhan-186-23054-article.html), [Nâng lên 300 triệu/tháng (Thông tư 41/2025)](https://nguoiquansat.vn/chinh-thuc-nang-han-muc-giao-dich-vi-dien-tu-len-300-trieu-dong-thang-253808.html)
