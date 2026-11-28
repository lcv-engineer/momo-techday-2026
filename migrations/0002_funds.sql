-- Quỹ, góp, chuyến đi, chi tiêu, biểu quyết, tất toán, proposal, job (tech spec §4).
-- Không lưu lý do kẹt tiền của thành viên (BL §8.3).

ALTER TABLE accounts DROP CONSTRAINT accounts_type_check,
    ADD CONSTRAINT accounts_type_check CHECK (type IN ('wallet', 'bank_sim', 'system', 'fund'));

ALTER TABLE messages
    ADD COLUMN fund_id     UUID,
    ADD COLUMN card        JSONB,                                   -- thẻ xác nhận / biểu quyết
    ADD COLUMN status      TEXT NOT NULL DEFAULT 'sent' CHECK (status IN ('draft', 'sent')),  -- draft: chờ chủ quỹ duyệt (dịp tang)
    ADD COLUMN approved_by UUID REFERENCES users(id);
ALTER TABLE messages ALTER COLUMN to_user DROP NOT NULL;           -- NULL = tin vào nhóm
ALTER TABLE messages DROP CONSTRAINT messages_channel_check,
    ADD CONSTRAINT messages_channel_check CHECK (channel IN ('in_app', 'system', 'group', 'agent'));

ALTER TABLE llm_calls
    ADD COLUMN request       JSONB,   -- chỉ ghi khi LLM_CAPTURE=1
    ADD COLUMN response      JSONB,   -- chỉ ghi khi LLM_CAPTURE=1
    ADD COLUMN input_tokens  INT,     -- luôn ghi, để tính chi phí LLM mỗi quỹ
    ADD COLUMN output_tokens INT;

CREATE TABLE funds (
    id             UUID PRIMARY KEY,
    session_id     UUID NOT NULL REFERENCES sandbox_sessions(id) ON DELETE CASCADE,
    owner_id       UUID NOT NULL REFERENCES users(id),
    account_id     UUID NOT NULL REFERENCES accounts(id),
    kind           TEXT NOT NULL CHECK (kind IN ('one_off', 'trip', 'family', 'birthday')),
    title          TEXT NOT NULL CHECK (length(title) <= 200),
    occasion       TEXT NOT NULL CHECK (occasion IN ('happy', 'neutral', 'sensitive')),
    transparent    BOOLEAN NOT NULL DEFAULT false,
    vote_pct       INT NOT NULL DEFAULT 30 CHECK (vote_pct BETWEEN 1 AND 100),
    vote_abs       BIGINT NOT NULL DEFAULT 2000000 CHECK (vote_abs > 0),
    split_mode     TEXT NOT NULL DEFAULT 'equal' CHECK (split_mode IN ('equal', 'items')),
    deadline_sim   TIMESTAMPTZ,
    honoree_id     UUID REFERENCES users(id),
    status         TEXT NOT NULL DEFAULT 'draft'
                   CHECK (status IN ('draft', 'collecting', 'spending', 'confirming', 'closed', 'cancelled')),
    surplus_mode   TEXT NOT NULL DEFAULT 'by_share' CHECK (surplus_mode IN ('by_share', 'equal', 'roll', 'keep')),
    created_at_sim TIMESTAMPTZ NOT NULL
);
CREATE INDEX funds_session_idx ON funds(session_id);

ALTER TABLE messages ADD CONSTRAINT messages_fund_fk FOREIGN KEY (fund_id) REFERENCES funds(id) ON DELETE CASCADE;

CREATE TABLE fund_members (
    fund_id          UUID NOT NULL REFERENCES funds(id) ON DELETE CASCADE,
    user_id          UUID NOT NULL REFERENCES users(id),
    role             TEXT NOT NULL CHECK (role IN ('owner', 'co', 'member')),
    pact_accepted_at TIMESTAMPTZ,
    spend_enabled    BOOLEAN NOT NULL DEFAULT false,
    daily_limit      BIGINT CHECK (daily_limit > 0),
    left_at          TIMESTAMPTZ,
    PRIMARY KEY (fund_id, user_id)
);

CREATE TABLE periods (
    id         UUID PRIMARY KEY,
    fund_id    UUID NOT NULL REFERENCES funds(id) ON DELETE CASCADE,
    no         INT NOT NULL CHECK (no >= 1),
    due_at_sim TIMESTAMPTZ NOT NULL,
    UNIQUE (fund_id, no)
);

CREATE TABLE obligations (
    id          UUID PRIMARY KEY,
    period_id   UUID NOT NULL REFERENCES periods(id) ON DELETE CASCADE,
    user_id     UUID NOT NULL REFERENCES users(id),
    amount_due  BIGINT NOT NULL CHECK (amount_due > 0),
    due_at_sim  TIMESTAMPTZ NOT NULL,
    pay_code    TEXT NOT NULL UNIQUE,
    arrangement TEXT CHECK (arrangement IN ('installment', 'deferred')),  -- chỉ trả cho chính người đó và chủ quỹ
    parent_id   UUID REFERENCES obligations(id)                          -- dòng gốc khi chia đợt
);
CREATE INDEX obligations_period_idx ON obligations(period_id);
CREATE INDEX obligations_user_idx ON obligations(user_id);

CREATE TABLE payments (
    id             UUID PRIMARY KEY,
    fund_id        UUID NOT NULL REFERENCES funds(id) ON DELETE CASCADE,
    source         TEXT NOT NULL CHECK (source IN ('wallet', 'bank_qr', 'cash', 'bnpl_sim')),  -- bnpl_sim chỉ trả cho chính người đó
    amount         BIGINT NOT NULL CHECK (amount > 0),
    memo           TEXT NOT NULL DEFAULT '' CHECK (length(memo) <= 500),
    payer_name     TEXT NOT NULL DEFAULT '',
    payer_user_id  UUID REFERENCES users(id),
    tx_id          UUID REFERENCES transactions(id),
    obligation_id  UUID REFERENCES obligations(id),
    match          TEXT NOT NULL DEFAULT 'none' CHECK (match IN ('code', 'ai', 'manual', 'none')),
    confidence     REAL,
    cash_state     TEXT CHECK (cash_state IN ('pending', 'confirmed', 'disputed')),
    cash_reminders INT NOT NULL DEFAULT 0,
    created_at_sim TIMESTAMPTZ NOT NULL,
    CHECK ((source = 'cash') = (cash_state IS NOT NULL))  -- chỉ tiền mặt mới có trạng thái xác nhận
);
CREATE INDEX payments_fund_idx ON payments(fund_id);

CREATE TABLE trips (
    fund_id           UUID PRIMARY KEY REFERENCES funds(id) ON DELETE CASCADE,
    phase             TEXT NOT NULL DEFAULT 'kickoff'
                      CHECK (phase IN ('kickoff', 'planning', 'collecting', 'pre_trip', 'traveling', 'settling', 'closed')),
    origin            TEXT NOT NULL,
    destination       TEXT,
    people            INT NOT NULL CHECK (people >= 1),
    days              INT NOT NULL CHECK (days >= 1),
    budget_per_person BIGINT NOT NULL CHECK (budget_per_person > 0),
    depart_sim        TIMESTAMPTZ,
    return_sim        TIMESTAMPTZ,
    collect_day       INT CHECK (collect_day BETWEEN 1 AND 28),
    monthly_amount    BIGINT CHECK (monthly_amount > 0),
    lock_days         INT NOT NULL DEFAULT 14,
    buffer_pct        INT NOT NULL DEFAULT 10,
    alert_pct         INT NOT NULL DEFAULT 80,
    plan              JSONB,
    pact              JSONB
);

CREATE TABLE service_catalog (                      -- seed, giả lập
    id          UUID PRIMARY KEY,
    kind        TEXT NOT NULL CHECK (kind IN ('bus', 'flight', 'stay', 'ticket')),
    destination TEXT NOT NULL,
    name        TEXT NOT NULL,
    price       BIGINT NOT NULL CHECK (price > 0),
    refundable  BOOLEAN NOT NULL DEFAULT false
);
CREATE INDEX service_catalog_dest_idx ON service_catalog(destination);

CREATE TABLE price_estimates (                      -- seed, giả lập
    destination        TEXT NOT NULL,
    category           TEXT NOT NULL CHECK (category IN ('transport', 'stay', 'food', 'activity')),
    per_person_per_day BIGINT NOT NULL CHECK (per_person_per_day > 0),
    PRIMARY KEY (destination, category)
);

CREATE TABLE plan_items (
    id         UUID PRIMARY KEY,
    fund_id    UUID NOT NULL REFERENCES funds(id) ON DELETE CASCADE,
    category   TEXT NOT NULL CHECK (category IN ('transport', 'stay', 'food', 'activity', 'buffer')),
    name       TEXT NOT NULL,
    est_amount BIGINT NOT NULL CHECK (est_amount > 0),
    catalog_id UUID REFERENCES service_catalog(id),
    refundable BOOLEAN NOT NULL DEFAULT false,
    status     TEXT NOT NULL DEFAULT 'planned' CHECK (status IN ('planned', 'purchased', 'cancelled')),
    expense_id UUID                                  -- FK thêm sau khi có bảng expenses
);
CREATE INDEX plan_items_fund_idx ON plan_items(fund_id);

CREATE TABLE trip_options (                         -- khi chưa có điểm đến
    id             UUID PRIMARY KEY,
    fund_id        UUID NOT NULL REFERENCES funds(id) ON DELETE CASCADE,
    destination    TEXT NOT NULL,
    est_per_person BIGINT NOT NULL CHECK (est_per_person > 0),
    reason         TEXT NOT NULL DEFAULT '',
    source         TEXT NOT NULL CHECK (source IN ('agent', 'member'))
);

CREATE TABLE receipts (
    id        UUID PRIMARY KEY,
    fund_id   UUID NOT NULL REFERENCES funds(id) ON DELETE CASCADE,
    mime      TEXT NOT NULL CHECK (mime IN ('image/jpeg', 'image/png', 'image/webp')),
    bytes     BYTEA NOT NULL CHECK (octet_length(bytes) <= 2 * 1024 * 1024),
    extracted JSONB
);

CREATE TABLE expenses (
    id                UUID PRIMARY KEY,
    fund_id           UUID NOT NULL REFERENCES funds(id) ON DELETE CASCADE,
    created_by        UUID NOT NULL REFERENCES users(id),
    payer             TEXT NOT NULL CHECK (payer IN ('fund', 'member')),
    advanced_by       UUID REFERENCES users(id),
    amount            BIGINT NOT NULL CHECK (amount > 0),
    category          TEXT NOT NULL DEFAULT '',
    merchant          TEXT NOT NULL DEFAULT '',
    receipt_id        UUID REFERENCES receipts(id),
    no_receipt_reason TEXT,
    plan_item_id      UUID REFERENCES plan_items(id),
    split             TEXT NOT NULL DEFAULT 'equal' CHECK (split IN ('equal', 'items')),
    status            TEXT NOT NULL DEFAULT 'draft'
                      CHECK (status IN ('draft', 'voting', 'approved', 'rejected', 'paid', 'contested')),
    tx_id             UUID REFERENCES transactions(id),
    created_at_sim    TIMESTAMPTZ NOT NULL,
    CHECK ((payer = 'member') = (advanced_by IS NOT NULL))
);
CREATE INDEX expenses_fund_idx ON expenses(fund_id);

ALTER TABLE plan_items ADD CONSTRAINT plan_items_expense_fk FOREIGN KEY (expense_id) REFERENCES expenses(id);

CREATE TABLE expense_present (                      -- người có mặt; mặc định cả nhóm
    expense_id UUID NOT NULL REFERENCES expenses(id) ON DELETE CASCADE,
    user_id    UUID NOT NULL REFERENCES users(id),
    PRIMARY KEY (expense_id, user_id)
);

CREATE TABLE expense_items (
    id         UUID PRIMARY KEY,
    expense_id UUID NOT NULL REFERENCES expenses(id) ON DELETE CASCADE,
    name       TEXT NOT NULL,
    qty        INT NOT NULL DEFAULT 1 CHECK (qty >= 1),
    price      BIGINT NOT NULL CHECK (price >= 0),
    kind       TEXT NOT NULL DEFAULT 'shared' CHECK (kind IN ('shared', 'personal'))
);

CREATE TABLE item_claims (
    item_id UUID NOT NULL REFERENCES expense_items(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id),
    PRIMARY KEY (item_id, user_id)
);

CREATE TABLE expense_exceptions (                   -- "t không uống bia"
    id         UUID PRIMARY KEY,
    expense_id UUID REFERENCES expenses(id) ON DELETE CASCADE,
    user_id    UUID NOT NULL REFERENCES users(id),
    raw_text   TEXT NOT NULL CHECK (length(raw_text) <= 1000),
    parsed     JSONB,
    applied    BOOLEAN NOT NULL DEFAULT false
);

CREATE TABLE votes (
    id            UUID PRIMARY KEY,
    fund_id       UUID NOT NULL REFERENCES funds(id) ON DELETE CASCADE,
    subject       TEXT NOT NULL CHECK (subject IN ('plan', 'destination', 'expense', 'purchase', 'shortfall',
                                                   'pact_change', 'transparent_off', 'replacement')),
    subject_id    UUID,
    closes_at_sim TIMESTAMPTZ NOT NULL,
    status        TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'passed', 'rejected', 'owner_decides'))
);
CREATE INDEX votes_fund_idx ON votes(fund_id);

CREATE TABLE ballots (
    vote_id UUID NOT NULL REFERENCES votes(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id),
    choice  TEXT NOT NULL CHECK (choice IN ('yes', 'no')),
    PRIMARY KEY (vote_id, user_id)
);

CREATE TABLE settlement_confirms (
    fund_id UUID NOT NULL REFERENCES funds(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id),
    status  TEXT NOT NULL CHECK (status IN ('ok', 'dispute')),
    note    TEXT CHECK (length(note) <= 500),
    at_sim  TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (fund_id, user_id)
);

CREATE TABLE proposals (
    id         UUID PRIMARY KEY,
    session_id UUID NOT NULL REFERENCES sandbox_sessions(id) ON DELETE CASCADE,
    fund_id    UUID REFERENCES funds(id) ON DELETE CASCADE,
    user_id    UUID NOT NULL REFERENCES users(id),
    intent     TEXT NOT NULL,
    payload    JSONB NOT NULL,
    status     TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'confirmed', 'cancelled')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE jobs (
    id         UUID PRIMARY KEY,
    session_id UUID NOT NULL REFERENCES sandbox_sessions(id) ON DELETE CASCADE,
    fund_id    UUID REFERENCES funds(id) ON DELETE CASCADE,
    kind       TEXT NOT NULL,
    run_at_sim TIMESTAMPTZ NOT NULL,
    payload    JSONB NOT NULL DEFAULT '{}',
    done_at    TIMESTAMPTZ
);
CREATE INDEX jobs_due_idx ON jobs(session_id, run_at_sim) WHERE done_at IS NULL;
