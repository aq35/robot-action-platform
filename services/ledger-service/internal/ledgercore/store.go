package ledgercore

import (
	"context"
	"errors"
	"fmt"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"
	"github.com/jackc/pgx/v5/pgxpool"
)

type Store struct {
	pool *pgxpool.Pool
}

func NewStore(pool *pgxpool.Pool) *Store {
	return &Store{pool: pool}
}

func isUniqueViolation(err error) bool {
	var pgErr *pgconn.PgError
	return errors.As(err, &pgErr) && pgErr.Code == "23505"
}

func (s *Store) CreateAccount(ctx context.Context, ownerUserID, currency string) (*Account, error) {
	var a Account
	err := s.pool.QueryRow(ctx, `
		INSERT INTO accounts (owner_user_id, currency)
		VALUES ($1, $2)
		RETURNING id, owner_user_id, currency, balance_minor_units
	`, ownerUserID, currency).Scan(&a.ID, &a.OwnerUserID, &a.Currency, &a.BalanceMinorUnits)
	if isUniqueViolation(err) {
		return nil, ErrAccountAlreadyExists
	}
	if err != nil {
		return nil, fmt.Errorf("insert account: %w", err)
	}
	return &a, nil
}

func (s *Store) GetBalance(ctx context.Context, accountID string) (*Account, error) {
	var a Account
	err := s.pool.QueryRow(ctx, `
		SELECT id, owner_user_id, currency, balance_minor_units FROM accounts WHERE id = $1
	`, accountID).Scan(&a.ID, &a.OwnerUserID, &a.Currency, &a.BalanceMinorUnits)
	if errors.Is(err, pgx.ErrNoRows) {
		return nil, ErrAccountNotFound
	}
	if err != nil {
		return nil, fmt.Errorf("query account: %w", err)
	}
	return &a, nil
}

const entryColumns = "id, debit_account_id, credit_account_id, amount_minor_units, currency, description, created_at"

func scanEntry(row pgx.Row) (JournalEntry, error) {
	var e JournalEntry
	err := row.Scan(&e.ID, &e.DebitAccountID, &e.CreditAccountID, &e.AmountMinorUnits, &e.Currency, &e.Description, &e.CreatedAt)
	return e, err
}

// ListEntries returns entries touching accountID, most recent first, along
// with a page token for the next page (empty once there are no more).
func (s *Store) ListEntries(ctx context.Context, accountID string, pageSize int32, pageToken string) ([]JournalEntry, string, error) {
	if pageSize <= 0 || pageSize > 100 {
		pageSize = 20
	}

	const base = `SELECT ` + entryColumns + ` FROM journal_entries WHERE (debit_account_id = $1 OR credit_account_id = $1)`

	var rows pgx.Rows
	var err error
	if pageToken == "" {
		rows, err = s.pool.Query(ctx, base+` ORDER BY created_at DESC, id DESC LIMIT $2`, accountID, pageSize)
	} else {
		cursorTime, cursorID, decodeErr := decodeCursor(pageToken)
		if decodeErr != nil {
			return nil, "", decodeErr
		}
		rows, err = s.pool.Query(ctx, base+`
			AND (created_at, id) < ($2, $3)
			ORDER BY created_at DESC, id DESC LIMIT $4
		`, accountID, cursorTime, cursorID, pageSize)
	}
	if err != nil {
		return nil, "", fmt.Errorf("query entries: %w", err)
	}
	defer rows.Close()

	var entries []JournalEntry
	for rows.Next() {
		e, err := scanEntry(rows)
		if err != nil {
			return nil, "", fmt.Errorf("scan entry: %w", err)
		}
		entries = append(entries, e)
	}
	if err := rows.Err(); err != nil {
		return nil, "", fmt.Errorf("iterate entries: %w", err)
	}

	nextToken := ""
	if int32(len(entries)) == pageSize {
		last := entries[len(entries)-1]
		nextToken = encodeCursor(last.CreatedAt, last.ID)
	}
	return entries, nextToken, nil
}
