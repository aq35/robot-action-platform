package ledgercore

import "errors"

var (
	ErrAccountNotFound            = errors.New("account not found")
	ErrAccountAlreadyExists       = errors.New("account already exists for this user and currency")
	ErrCurrencyMismatch           = errors.New("account currency does not match request currency")
	ErrInsufficientFunds          = errors.New("insufficient funds")
	ErrSameAccount                = errors.New("debit and credit account must differ")
	ErrIdempotencyInProgress      = errors.New("a request with this idempotency key is still being processed")
	ErrIdempotencyPayloadMismatch = errors.New("idempotency key reused with a different request payload")
)
