// Package grpcserver implements the internal-only ledger.v1.LedgerService
// contract (see docs/adr/0006). It is reached on a separate port from the
// public HTTP API and is meant to be called only by other internal services
// (e.g. a future transaction-service) — network-level restriction (security
// group / internal listener) is enforced at the infra layer, not here.
package grpcserver

import (
	"context"
	"errors"
	"time"

	"google.golang.org/grpc/codes"
	"google.golang.org/grpc/status"

	"github.com/kazumahosobe/turbo-octo-funicular/pkg/ledgerpb"
	"github.com/kazumahosobe/turbo-octo-funicular/services/ledger-service/internal/ledgercore"
)

type Server struct {
	ledgerpb.UnimplementedLedgerServiceServer
	store *ledgercore.Store
}

func New(store *ledgercore.Store) *Server {
	return &Server{store: store}
}

func (s *Server) PostJournalEntry(
	ctx context.Context,
	req *ledgerpb.PostJournalEntryRequest,
) (*ledgerpb.PostJournalEntryResponse, error) {
	if req.GetIdempotencyKey() == "" {
		return nil, status.Error(codes.InvalidArgument, "idempotency_key is required")
	}

	entryID, err := s.store.PostJournalEntry(ctx, ledgercore.PostJournalEntryParams{
		IdempotencyKey:   req.GetIdempotencyKey(),
		DebitAccountID:   req.GetDebitAccountId(),
		CreditAccountID:  req.GetCreditAccountId(),
		AmountMinorUnits: req.GetAmountMinorUnits(),
		Currency:         req.GetCurrency(),
		Description:      req.GetDescription(),
	})
	if err != nil {
		return nil, toGRPCError(err)
	}
	return &ledgerpb.PostJournalEntryResponse{EntryId: entryID}, nil
}

func (s *Server) CreateAccount(
	ctx context.Context,
	req *ledgerpb.CreateAccountRequest,
) (*ledgerpb.CreateAccountResponse, error) {
	account, err := s.store.CreateAccount(ctx, req.GetOwnerUserId(), req.GetCurrency())
	if err != nil {
		return nil, toGRPCError(err)
	}
	return &ledgerpb.CreateAccountResponse{AccountId: account.ID}, nil
}

func (s *Server) GetBalance(
	ctx context.Context,
	req *ledgerpb.GetBalanceRequest,
) (*ledgerpb.GetBalanceResponse, error) {
	account, err := s.store.GetBalance(ctx, req.GetAccountId())
	if err != nil {
		return nil, toGRPCError(err)
	}
	return &ledgerpb.GetBalanceResponse{
		BalanceMinorUnits: account.BalanceMinorUnits,
		Currency:          account.Currency,
	}, nil
}

func (s *Server) ListEntries(
	ctx context.Context,
	req *ledgerpb.ListEntriesRequest,
) (*ledgerpb.ListEntriesResponse, error) {
	entries, nextToken, err := s.store.ListEntries(ctx, req.GetAccountId(), req.GetPageSize(), req.GetPageToken())
	if err != nil {
		return nil, toGRPCError(err)
	}

	pbEntries := make([]*ledgerpb.JournalEntry, len(entries))
	for i, e := range entries {
		pbEntries[i] = &ledgerpb.JournalEntry{
			EntryId:          e.ID,
			DebitAccountId:   e.DebitAccountID,
			CreditAccountId:  e.CreditAccountID,
			AmountMinorUnits: e.AmountMinorUnits,
			Currency:         e.Currency,
			Description:      e.Description,
			CreatedAt:        e.CreatedAt.UTC().Format(time.RFC3339Nano),
		}
	}
	return &ledgerpb.ListEntriesResponse{Entries: pbEntries, NextPageToken: nextToken}, nil
}

func toGRPCError(err error) error {
	switch {
	case errors.Is(err, ledgercore.ErrAccountNotFound):
		return status.Error(codes.NotFound, err.Error())
	case errors.Is(err, ledgercore.ErrAccountAlreadyExists):
		return status.Error(codes.AlreadyExists, err.Error())
	case errors.Is(err, ledgercore.ErrCurrencyMismatch), errors.Is(err, ledgercore.ErrSameAccount):
		return status.Error(codes.InvalidArgument, err.Error())
	case errors.Is(err, ledgercore.ErrInsufficientFunds):
		return status.Error(codes.FailedPrecondition, err.Error())
	case errors.Is(err, ledgercore.ErrIdempotencyPayloadMismatch):
		return status.Error(codes.InvalidArgument, err.Error())
	case errors.Is(err, ledgercore.ErrIdempotencyInProgress):
		// The caller should retry shortly rather than treat this as a
		// permanent failure. A true "wait for the in-flight attempt to
		// finish and return its result" mode is not implemented — see
		// docs/architecture/reliability-checklist.md Area 1.
		return status.Error(codes.Aborted, err.Error())
	default:
		return status.Error(codes.Internal, "internal error")
	}
}
