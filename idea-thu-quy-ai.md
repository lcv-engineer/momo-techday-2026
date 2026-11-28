# Thủ quỹ AI cho Quỹ MoMo

## Problem Statement
Người Việt góp tiền chung rất thường xuyên: mừng cưới, quà sếp, họp lớp, đi du lịch. Người đứng ra thu là người khổ nhất: phải nhắc từng người, dò sao kê xem ai đóng chưa, ngại nhắc vì sợ mất lòng. Chỉ cần một khoản chi mập mờ là cả nhóm nghi ngờ. MoMo đã có tính năng Quỹ để góp và giữ tiền chung, nhưng toàn bộ việc nhắc, đối soát và giải trình vẫn do người thủ quỹ tự làm bằng tay.

**Người dùng mục tiêu:** người hay phải đứng ra thu tiền nhóm (trưởng phòng, lớp trưởng cựu học sinh, người tổ chức chuyến đi), các thành viên góp tiền, và MoMo (tăng người dùng mới qua nhóm, giữ tiền lại trong ví).

## Solution
Thủ quỹ AI: một agent lo trọn phần việc của người thủ quỹ, xây trên tính năng Quỹ có sẵn.

1. **Tạo quỹ bằng lời:** "Góp quà cưới Minh, cả phòng mỗi người 500k, hạn thứ 6". Agent tạo Quỹ, đặt mức góp và hạn, gửi link và QR vào nhóm chat.
2. **Tự đối soát:** khớp tiền góp qua MoMo, QR ngân hàng và tiền mặt chủ quỹ ghi nhận. Biết ai đã đóng, đóng thiếu hay đóng trùng.
3. **Nhắc khéo:** nhắc riêng từng người chưa đóng, đúng giọng theo dịp: vui vẻ cho đám cưới, tế nhị cho đám tang.
4. **Chi minh bạch:** mỗi khoản chi kèm ảnh hóa đơn. Khoản lớn hơn ngưỡng thì cả nhóm biểu quyết trước khi chi.
5. **Báo cáo và tất toán:** tự làm báo cáo thu chi gửi cả nhóm. Tiền dư được hoàn lại chia đều hoặc chuyển sang quỹ sau.

### Mở rộng
- **P0 – Đi du lịch (full flow):** tích tiền hằng tháng theo lịch → chọn điểm đến → lên kế hoạch → báo thiếu bao nhiêu so với ngân sách, có ngưỡng, nhắc mọi người khi thiếu → trong chuyến ghi chi → sau chuyến cân bằng để ai cũng bỏ ra bằng nhau. Thành viên thiếu tiền được gợi ý tính năng cho vay / Ví Trả Sau. Báo cáo thu chi.
- **P1 – Gia đình:** báo cáo thu chi hằng tháng cho từng thành viên, agent đóng tiền điện.
- **P1 – Sinh nhật nhóm.**
- **P1 – Người đang khó khăn:** agent nhắn riêng, cho góp sau bằng Ví Trả Sau hoặc góp ít hơn, không ai biết.
- **P1 – Lưu trữ hóa đơn:** để audit về sau, chia hóa đơn giữa các nhóm đi chơi.

### Demo
Giám khảo A nói một câu để tạo quỹ. Giám khảo B góp qua QR, bảng cập nhật ngay. Giám khảo C chưa góp và nhận lời nhắc khéo. Chủ quỹ chi tiền mua quà, cả nhóm biểu quyết. Cuối cùng báo cáo thu chi tự sinh và tiền dư tự hoàn.

**Timeline:** hạn nộp MVP 02/12/2026. Yêu cầu: xong P0, show cơ bản P1.
