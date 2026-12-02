-- UC10 chỉnh kế hoạch bằng lời (quyết định 01/12, đúng phạm vi sơ đồ use case: giai đoạn 1, quỹ còn nháp).
-- Kế hoạch mới thay kế hoạch cũ: biểu quyết kế hoạch cũ chuyển 'cancelled' để không còn tự chốt khi hết hạn.
ALTER TABLE votes DROP CONSTRAINT votes_status_check,
    ADD CONSTRAINT votes_status_check CHECK (status IN ('open', 'passed', 'rejected', 'owner_decides', 'cancelled'));
