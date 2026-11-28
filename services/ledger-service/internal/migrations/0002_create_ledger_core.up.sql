-- Ledger core (see docs/adr/0006). One account per (user, currency) — see
-- docs/adr/0008.
CREATE TABLE accounts (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    owner_user_id UUID NOT NULL REFERENCES users(id),
    currency VARCHAR(3) NOT NULL,
    balance_minor_units BIGINT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (owner_user_id, currency)
);

-- Checked (and written) in the same transaction as the journal entry it
-- guards, before the entry itself — a retried request with the same key
-- either gets told to retry (first attempt still in_progress) or replays
-- the original result (completed), and never double-posts.
-- See docs/reliability-checklist.md Area 1.
CREATE TABLE idempotency_keys (
    key TEXT PRIMARY KEY,
    request_hash TEXT NOT NULL,
    journal_entry_id UUID,
    status TEXT NOT NULL DEFAULT 'in_progress' CHECK (status IN ('in_progress', 'completed')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Partitioned by month (docs/reliability-checklist.md Area 3). Partitions
-- for a few months around "now" are created below; nothing yet automates
-- adding more as the window runs out (pg_partman or a scheduled job would —
-- see docs/adr/0004's known gaps).
CREATE TABLE journal_entries (
    id UUID NOT NULL DEFAULT gen_random_uuid(),
    debit_account_id UUID NOT NULL REFERENCES accounts(id),
    credit_account_id UUID NOT NULL REFERENCES accounts(id),
    amount_minor_units BIGINT NOT NULL CHECK (amount_minor_units > 0),
    currency VARCHAR(3) NOT NULL,
    description TEXT,
    idempotency_key TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (id, created_at)
) PARTITION BY RANGE (created_at);

CREATE INDEX ON journal_entries (debit_account_id, created_at);
CREATE INDEX ON journal_entries (credit_account_id, created_at);

DO $$
DECLARE
    start_month date := (date_trunc('month', now()) - interval '1 month')::date;
    i integer;
    part_start date;
    part_end date;
    part_name text;
BEGIN
    FOR i IN 0..4 LOOP
        part_start := (start_month + (i || ' month')::interval)::date;
        part_end := (start_month + ((i + 1) || ' month')::interval)::date;
        part_name := 'journal_entries_' || to_char(part_start, 'YYYY_MM');
        EXECUTE format(
            'CREATE TABLE %I PARTITION OF journal_entries FOR VALUES FROM (%L) TO (%L)',
            part_name, part_start, part_end
        );
    END LOOP;
END $$;

-- Transactional outbox: written in the same transaction as the journal
-- entry it describes. Producer side only — no worker publishes these to
-- EventBridge/SNS yet (docs/reliability-checklist.md Area 4).
CREATE TABLE outbox_events (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    event_type TEXT NOT NULL,
    payload JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    published_at TIMESTAMPTZ
);

CREATE INDEX idx_outbox_events_unpublished ON outbox_events (created_at) WHERE published_at IS NULL;
