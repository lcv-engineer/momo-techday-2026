-- Schema ban đầu. Xem tech spec §3.
-- Số dư không lưu trong bảng nào: số dư = SUM(ledger_entries.delta).

CREATE TABLE sandbox_sessions (
    id              UUID PRIMARY KEY,
    token           TEXT NOT NULL UNIQUE,
    clock_offset_s  BIGINT NOT NULL DEFAULT 0,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at      TIMESTAMPTZ NOT NULL,
    scenario_state  JSONB NOT NULL DEFAULT '{}'::jsonb
);

CREATE TABLE users (
    id            UUID PRIMARY KEY,
    session_id    UUID NOT NULL REFERENCES sandbox_sessions(id) ON DELETE CASCADE,
    display_name  TEXT NOT NULL,
    kind          TEXT NOT NULL CHECK (kind IN ('personal', 'merchant', 'system')),
    role          TEXT NOT NULL,          -- sender | receiver | contact | stranger_bot | system
    is_bot        BOOLEAN NOT NULL DEFAULT false,
    created_at_sim TIMESTAMPTZ NOT NULL
);
CREATE INDEX users_session_idx ON users(session_id);

CREATE TABLE accounts (
    id           UUID PRIMARY KEY,
    user_id      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    session_id   UUID NOT NULL REFERENCES sandbox_sessions(id) ON DELETE CASCADE,
    type         TEXT NOT NULL CHECK (type IN ('wallet', 'bank_sim', 'system')),
    number       TEXT NOT NULL,
    bank_code    TEXT,
    holder_name  TEXT NOT NULL,
    UNIQUE (session_id, number)
);

CREATE TABLE contacts (
    owner_user_id  UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    account_id     UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    alias          TEXT NOT NULL,
    PRIMARY KEY (owner_user_id, account_id)
);

CREATE TABLE precheck_events (
    id              UUID PRIMARY KEY,
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    draft           JSONB NOT NULL,
    features        JSONB NOT NULL,
    score           DOUBLE PRECISION NOT NULL,
    signals         TEXT[] NOT NULL,
    message         TEXT,
    decision        TEXT CHECK (decision IN ('confirmed', 'edited', 'abandoned')),
    llm_latency_ms  INTEGER,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE transactions (
    id               UUID PRIMARY KEY,
    session_id       UUID NOT NULL REFERENCES sandbox_sessions(id) ON DELETE CASCADE,
    from_account     UUID NOT NULL REFERENCES accounts(id),
    to_account       UUID NOT NULL REFERENCES accounts(id),
    amount           BIGINT NOT NULL CHECK (amount > 0),
    memo             TEXT NOT NULL DEFAULT '',
    kind             TEXT NOT NULL CHECK (kind IN ('transfer', 'refund', 'topup')),
    refund_of_tx_id  UUID REFERENCES transactions(id),
    status           TEXT NOT NULL DEFAULT 'completed',
    idempotency_key  TEXT NOT NULL UNIQUE,
    precheck_id      UUID REFERENCES precheck_events(id),
    created_at_sim   TIMESTAMPTZ NOT NULL,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (from_account <> to_account)
);
CREATE INDEX transactions_from_idx ON transactions(from_account, created_at_sim DESC);
CREATE INDEX transactions_to_idx ON transactions(to_account, created_at_sim DESC);

CREATE TABLE ledger_entries (
    id          BIGSERIAL PRIMARY KEY,
    tx_id       UUID NOT NULL REFERENCES transactions(id) ON DELETE CASCADE,
    account_id  UUID NOT NULL REFERENCES accounts(id),
    delta       BIGINT NOT NULL
);
CREATE INDEX ledger_account_idx ON ledger_entries(account_id);

CREATE TABLE refund_cases (
    id              UUID PRIMARY KEY,
    original_tx_id  UUID NOT NULL UNIQUE REFERENCES transactions(id),
    requester_id    UUID NOT NULL REFERENCES users(id),
    channel         TEXT NOT NULL CHECK (channel IN ('wallet', 'bank')),
    state           TEXT NOT NULL,
    reason          TEXT NOT NULL DEFAULT '',
    verify_code     TEXT NOT NULL,     -- mã xác minh 6 ký tự (tech spec §9 #8)
    next_action_at  TIMESTAMPTZ,       -- theo đồng hồ sandbox
    decline_reason  TEXT,
    refund_tx_id    UUID REFERENCES transactions(id),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX refund_cases_due_idx ON refund_cases(next_action_at) WHERE next_action_at IS NOT NULL;

-- Chỉ được INSERT. Mỗi dòng mang hash của dòng trước (domain::evidence).
CREATE TABLE case_events (
    id         BIGSERIAL PRIMARY KEY,
    case_id    UUID NOT NULL REFERENCES refund_cases(id) ON DELETE CASCADE,
    type       TEXT NOT NULL,
    payload    TEXT NOT NULL,          -- JSON dạng chuỗi, giữ nguyên byte để kiểm hash
    at_sim     TIMESTAMPTZ NOT NULL,
    at_real    TEXT NOT NULL,          -- RFC3339, giữ nguyên chuỗi để kiểm hash
    prev_hash  TEXT NOT NULL,
    hash       TEXT NOT NULL UNIQUE
);
CREATE INDEX case_events_case_idx ON case_events(case_id, id);

CREATE TABLE messages (
    id          UUID PRIMARY KEY,
    session_id  UUID NOT NULL REFERENCES sandbox_sessions(id) ON DELETE CASCADE,
    from_user   UUID REFERENCES users(id),     -- NULL = hệ thống
    to_user     UUID NOT NULL REFERENCES users(id),
    channel     TEXT NOT NULL CHECK (channel IN ('in_app', 'external_sim', 'system')),
    text        TEXT NOT NULL CHECK (length(text) <= 1000),
    image_key   TEXT,
    case_id     UUID REFERENCES refund_cases(id),
    created_at_sim TIMESTAMPTZ NOT NULL
);
CREATE INDEX messages_to_idx ON messages(to_user, created_at_sim DESC);

CREATE TABLE shield_alerts (
    id             UUID PRIMARY KEY,
    user_id        UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    inbound_tx_id  UUID REFERENCES transactions(id),
    message_id     UUID REFERENCES messages(id),
    level          TEXT NOT NULL CHECK (level IN ('green', 'amber', 'red')),
    rule_signals   TEXT[] NOT NULL,
    llm_signals    TEXT[] NOT NULL,
    explanation    TEXT NOT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE dossiers (
    id        UUID PRIMARY KEY,
    case_id   UUID NOT NULL REFERENCES refund_cases(id) ON DELETE CASCADE,
    kind      TEXT NOT NULL CHECK (kind IN ('bank_trasoat', 'police_report', 'cskh_card')),
    pdf_key   TEXT,
    summary   JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE llm_calls (
    id             BIGSERIAL PRIMARY KEY,
    session_id     UUID,
    route          TEXT NOT NULL,
    model          TEXT NOT NULL,
    latency_ms     INTEGER NOT NULL,
    fallback_used  BOOLEAN NOT NULL,
    error          TEXT,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX llm_calls_day_idx ON llm_calls(created_at);
