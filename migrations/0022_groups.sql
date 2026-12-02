-- Nhóm và chủ quỹ (quyết định 02/12): chủ quỹ là người tạo nhóm, thêm từng người vào nhóm, và là người duy nhất lên
-- kế hoạch / đặt budget cho cả nhóm. Thành viên nhắn lên kèo thì agent gửi đề xuất cho chủ quỹ.
-- Mỗi phiên sandbox là một nhóm; người dùng thường chưa có trong bảng này là "danh bạ" chưa vào nhóm.
CREATE TABLE group_members (
    session_id   UUID NOT NULL REFERENCES sandbox_sessions(id) ON DELETE CASCADE,
    user_id      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role         TEXT NOT NULL CHECK (role IN ('owner', 'member')),
    added_at_sim TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (session_id, user_id)
);
-- Mỗi nhóm đúng một chủ.
CREATE UNIQUE INDEX group_members_one_owner ON group_members (session_id) WHERE role = 'owner';

-- Phiên có trước: mọi người dùng thường đã ở trong nhóm như trước; An (số 0901000001) là chủ.
INSERT INTO group_members (session_id, user_id, role, added_at_sim)
SELECT u.session_id, u.id,
       CASE WHEN a.number = '0901000001' THEN 'owner' ELSE 'member' END,
       now()
  FROM users u
  LEFT JOIN accounts a ON a.user_id = u.id AND a.type = 'wallet'
 WHERE u.kind = 'personal'
ON CONFLICT DO NOTHING;
