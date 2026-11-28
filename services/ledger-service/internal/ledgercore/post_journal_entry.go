package ledgercore

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"sort"

	"github.com/jackc/pgx/v5"
)

func requestHash(p PostJournalEntryParams) string {
	h := sha256.Sum256([]byte(fmt.Sprintf(
		"%s|%s|%d|%s|%s",
		p.DebitAccountID, p.CreditAccountID, p.AmountMinorUnits, p.Currency, p.Description,
	)))
	return hex.EncodeToString(h[:])
}

// PostJournalEntry records a double-entry transfer, guarded by
// idempotencyKey: a retry with the same key and the same payload replays
// the original result instead of posting twice; the same key with a
// different payload is rejected (docs/architecture/reliability-checklist.md Area 1).
//
// Deadlock avoidance: the two accounts are locked in a fixed order (sorted
// by id), regardless of which is debited and which is credited, so two
// concurrent transfers between the same pair of accounts can never lock
// them in opposite orders (docs/architecture/reliability-checklist.md Area 3).
func (s *Store) PostJournalEntry(ctx context.Context, p PostJournalEntryParams) (string, error) {
	if p.DebitAccountID == p.CreditAccountID {
		return "", ErrSameAccount
	}
	hash := requestHash(p)

	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return "", fmt.Errorf("begin transaction: %w", err)
	}
	defer tx.Rollback(ctx) //nolint:errcheck // no-op once committed

	entryID, err := claimIdempotencyKey(ctx, tx, p.IdempotencyKey, hash)
	if err != nil {
		return "", err
	}
	if entryID != "" {
		return entryID, nil // replayed a completed request
	}

	accountIDs := []string{p.DebitAccountID, p.CreditAccountID}
	sort.Strings(accountIDs)

	balances := make(map[string]int64, 2)
	for _, id := range accountIDs {
		var currency string
		var balance int64
		err := tx.QueryRow(ctx, `
			SELECT currency, balance_minor_units FROM accounts WHERE id = $1 FOR UPDATE
		`, id).Scan(&currency, &balance)
		if errors.Is(err, pgx.ErrNoRows) {
			return "", ErrAccountNotFound
		}
		if err != nil {
			return "", fmt.Errorf("lock account %s: %w", id, err)
		}
		if currency != p.Currency {
			return "", ErrCurrencyMismatch
		}
		balances[id] = balance
	}

	if balances[p.DebitAccountID] < p.AmountMinorUnits {
		return "", ErrInsufficientFunds
	}

	if _, err := tx.Exec(ctx, `
		UPDATE accounts SET balance_minor_units = balance_minor_units - $1, updated_at = now() WHERE id = $2
	`, p.AmountMinorUnits, p.DebitAccountID); err != nil {
		return "", fmt.Errorf("debit account: %w", err)
	}
	if _, err := tx.Exec(ctx, `
		UPDATE accounts SET balance_minor_units = balance_minor_units + $1, updated_at = now() WHERE id = $2
	`, p.AmountMinorUnits, p.CreditAccountID); err != nil {
		return "", fmt.Errorf("credit account: %w", err)
	}

	err = tx.QueryRow(ctx, `
		INSERT INTO journal_entries
			(debit_account_id, credit_account_id, amount_minor_units, currency, description, idempotency_key)
		VALUES ($1, $2, $3, $4, $5, $6)
		RETURNING id
	`, p.DebitAccountID, p.CreditAccountID, p.AmountMinorUnits, p.Currency, p.Description, p.IdempotencyKey).Scan(&entryID)
	if err != nil {
		return "", fmt.Errorf("insert journal entry: %w", err)
	}

	if err := writeOutboxEvent(ctx, tx, entryID, p); err != nil {
		return "", err
	}

	if _, err := tx.Exec(ctx, `
		UPDATE idempotency_keys SET status = 'completed', journal_entry_id = $1 WHERE key = $2
	`, entryID, p.IdempotencyKey); err != nil {
		return "", fmt.Errorf("mark idempotency key completed: %w", err)
	}

	if err := tx.Commit(ctx); err != nil {
		return "", fmt.Errorf("commit transaction: %w", err)
	}
	return entryID, nil
}

// claimIdempotencyKey returns ("", nil) if the caller now owns key and
// should proceed, (entryID, nil) if a prior completed request with the same
// payload already exists (replay), or a non-nil error (ErrIdempotencyInProgress,
// ErrIdempotencyPayloadMismatch, or a plain DB error) otherwise.
func claimIdempotencyKey(ctx context.Context, tx pgx.Tx, key, hash string) (string, error) {
	var inserted string
	err := tx.QueryRow(ctx, `
		INSERT INTO idempotency_keys (key, request_hash)
		VALUES ($1, $2)
		ON CONFLICT (key) DO NOTHING
		RETURNING request_hash
	`, key, hash).Scan(&inserted)
	if err == nil {
		return "", nil // we won the race; proceed
	}
	if !errors.Is(err, pgx.ErrNoRows) {
		return "", fmt.Errorf("insert idempotency key: %w", err)
	}

	var existingHash, existingStatus string
	var existingEntryID *string
	if err := tx.QueryRow(ctx, `
		SELECT request_hash, status, journal_entry_id FROM idempotency_keys WHERE key = $1
	`, key).Scan(&existingHash, &existingStatus, &existingEntryID); err != nil {
		return "", fmt.Errorf("load existing idempotency key: %w", err)
	}

	if existingHash != hash {
		return "", ErrIdempotencyPayloadMismatch
	}
	if existingStatus == "completed" && existingEntryID != nil {
		return *existingEntryID, nil
	}
	return "", ErrIdempotencyInProgress
}

func writeOutboxEvent(ctx context.Context, tx pgx.Tx, entryID string, p PostJournalEntryParams) error {
	payload, err := json.Marshal(map[string]any{
		"entryId":          entryID,
		"debitAccountId":   p.DebitAccountID,
		"creditAccountId":  p.CreditAccountID,
		"amountMinorUnits": p.AmountMinorUnits,
		"currency":         p.Currency,
	})
	if err != nil {
		return fmt.Errorf("marshal outbox payload: %w", err)
	}
	if _, err := tx.Exec(ctx, `
		INSERT INTO outbox_events (event_type, payload) VALUES ('JournalEntryPosted', $1)
	`, payload); err != nil {
		return fmt.Errorf("insert outbox event: %w", err)
	}
	return nil
}
