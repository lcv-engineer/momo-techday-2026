-- Câu LLM viết cho báo cáo và Trip Wrapped (report.narrate, wrapped.caption): viết một lần khi quỹ đã đóng
-- (số liệu không còn đổi), giữ lại để mỗi lần xem không gọi LLM lại. Có cả cờ dùng câu mẫu.
ALTER TABLE funds ADD COLUMN report_ai JSONB;
ALTER TABLE funds ADD COLUMN wrapped_ai JSONB;
