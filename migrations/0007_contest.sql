-- Khoản ứng tiền túi trên ngưỡng: nhóm có 24h để phản đối (BL §7.6). Quá bán người có quyền bầu phản đối
-- → khoản chi thành `contested`: người ứng tự chịu, không tính vào quỹ (quyết định 30/11).
ALTER TABLE expenses ADD COLUMN contest_until_sim TIMESTAMPTZ;

CREATE TABLE expense_objections (
    expense_id UUID NOT NULL REFERENCES expenses(id) ON DELETE CASCADE,
    user_id    UUID NOT NULL REFERENCES users(id),
    at_sim     TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (expense_id, user_id)
);
