package ledgercore

import "time"

type Account struct {
	ID                string
	OwnerUserID       string
	Currency          string
	BalanceMinorUnits int64
}

type JournalEntry struct {
	ID               string
	DebitAccountID   string
	CreditAccountID  string
	AmountMinorUnits int64
	Currency         string
	Description      string
	CreatedAt        time.Time
}

type PostJournalEntryParams struct {
	IdempotencyKey   string
	DebitAccountID   string
	CreditAccountID  string
	AmountMinorUnits int64
	Currency         string
	Description      string
}
