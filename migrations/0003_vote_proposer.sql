-- Người đề xuất: phiếu của họ một mình không đủ thông qua sớm (BL §6.5).
ALTER TABLE votes ADD COLUMN proposer_id UUID REFERENCES users(id);
