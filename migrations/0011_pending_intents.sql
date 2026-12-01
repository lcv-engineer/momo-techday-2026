-- Ý định đang chờ (ai-agents §15.1 mục 3, §15.2 mục 3; quyết định 01/12): agent hỏi lại phần còn thiếu và nhớ
-- phần đã có. Mỗi (người, quỹ) tối đa một; scope = fund_id, hoặc UUID 0 khi nhắn ngoài quỹ.
-- Hết hạn 30 phút giờ sandbox; hỏi tối đa 2 lần rồi hiện form điền sẵn.
CREATE TABLE pending_intents (
    user_id        UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    scope          UUID NOT NULL,
    route          JSONB NOT NULL,                 -- ai::router::Route đã gộp qua các lượt
    said           BIGINT[] NOT NULL DEFAULT '{}', -- số tiền có trong các câu trước (Guard)
    asks           INT NOT NULL CHECK (asks BETWEEN 1 AND 2),
    expires_at_sim TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (user_id, scope)
);
