-- Schema ban đầu: sandbox, người dùng, ví, sổ cái, tin nhắn, log LLM.
-- Số dư không lưu trong bảng nào: số dư = SUM(ledger_entries.delta).

CREATE TABLE sandbox_sessions (
    id              UUID PRIMARY KEY,
    token           TEXT NOT NULL UNIQUE,
    clock_offset_s  BIGINT NOT NULL DEFAULT 0,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at      TIMESTAMPTZ NOT NULL
);

CREATE TABLE users (
    id            UUID PRIMARY KEY,
    session_id    UUID NOT NULL REFERENCES sandbox_sessions(id) ON DELETE CASCADE,
    display_name  TEXT NOT NULL,
    kind          TEXT NOT NULL CHECK (kind IN ('personal', 'merchant', 'system')),
    role          TEXT NOT NULL,          -- member | system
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

CREATE TABLE transactions (
    id               UUID PRIMARY KEY,
    session_id       UUID NOT NULL REFERENCES sandbox_sessions(id) ON DELETE CASCADE,
    from_account     UUID NOT NULL REFERENCES accounts(id),
    to_account       UUID NOT NULL REFERENCES accounts(id),
    amount           BIGINT NOT NULL CHECK (amount > 0),
    memo             TEXT NOT NULL DEFAULT '',
    kind             TEXT NOT NULL CHECK (kind IN ('transfer', 'topup')),
    status           TEXT NOT NULL DEFAULT 'completed',
    idempotency_key  TEXT NOT NULL UNIQUE,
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

CREATE TABLE messages (
    id          UUID PRIMARY KEY,
    session_id  UUID NOT NULL REFERENCES sandbox_sessions(id) ON DELETE CASCADE,
    from_user   UUID REFERENCES users(id),     -- NULL = hệ thống
    to_user     UUID NOT NULL REFERENCES users(id),
    channel     TEXT NOT NULL CHECK (channel IN ('in_app', 'system')),
    text        TEXT NOT NULL CHECK (length(text) <= 1000),
    image_key   TEXT,
    created_at_sim TIMESTAMPTZ NOT NULL
);
CREATE INDEX messages_to_idx ON messages(to_user, created_at_sim DESC);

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
