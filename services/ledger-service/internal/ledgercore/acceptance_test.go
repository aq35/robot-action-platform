package ledgercore_test

// Acceptance tests: the requirements in docs/prd/ledger.md and
// docs/prd/global-service-platform.md, written so they can be executed.
// Scenario (docs/glossary/billing-terms.md): an end user pays a 1,000 JPY
// monthly fee and the payment confirmation reaches the ledger, possibly more
// than once. Needs Postgres; see internal/testdb.

import (
	"context"
	"errors"
	"sync"
	"testing"

	"github.com/jackc/pgx/v5/pgxpool"

	"github.com/kazumahosobe/turbo-octo-funicular/services/ledger-service/internal/ledgercore"
	"github.com/kazumahosobe/turbo-octo-funicular/services/ledger-service/internal/testdb"
)

const monthlyFee = 1_000 // JPY has no minor unit, so 1,000 JPY = 1000

type ledger struct {
	store         *ledgercore.Store
	pool          *pgxpool.Pool
	payer, payee  string // account ids
	payerStarting int64
}

func newLedger(t *testing.T) ledger {
	t.Helper()
	pool := testdb.Open(t)
	store := ledgercore.NewStore(pool)
	ctx := context.Background()

	payer, err := store.CreateAccount(ctx, testdb.CreateUser(t, pool, "end-user"), "JPY")
	if err != nil {
		t.Fatal(err)
	}
	payee, err := store.CreateAccount(ctx, testdb.CreateUser(t, pool, "provider"), "JPY")
	if err != nil {
		t.Fatal(err)
	}
	const starting = 100_000
	testdb.SetBalance(t, pool, payer.ID, starting)
	return ledger{store: store, pool: pool, payer: payer.ID, payee: payee.ID, payerStarting: starting}
}

func (l ledger) payment(key string, amount int64) ledgercore.PostJournalEntryParams {
	return ledgercore.PostJournalEntryParams{
		IdempotencyKey:   key,
		DebitAccountID:   l.payer,
		CreditAccountID:  l.payee,
		AmountMinorUnits: amount,
		Currency:         "JPY",
		Description:      "monthly fee",
	}
}

// assertPostedOnce checks the ledger reflects exactly `posts` payments of monthlyFee.
func (l ledger) assertPosted(t *testing.T, posts int64) {
	t.Helper()
	if got := testdb.Count(t, l.pool, "journal_entries"); int64(got) != posts {
		t.Errorf("journal entries = %d, want %d", got, posts)
	}
	if got := testdb.Count(t, l.pool, "outbox_events"); int64(got) != posts {
		t.Errorf("outbox events = %d, want %d", got, posts)
	}
	ctx := context.Background()
	payer, err := l.store.GetBalance(ctx, l.payer)
	if err != nil {
		t.Fatal(err)
	}
	payee, err := l.store.GetBalance(ctx, l.payee)
	if err != nil {
		t.Fatal(err)
	}
	if want := l.payerStarting - posts*monthlyFee; payer.BalanceMinorUnits != want {
		t.Errorf("payer balance = %d, want %d", payer.BalanceMinorUnits, want)
	}
	if want := posts * monthlyFee; payee.BalanceMinorUnits != want {
		t.Errorf("payee balance = %d, want %d", payee.BalanceMinorUnits, want)
	}
}

// 共通 PRD の成功指標: 同一のテスト決済通知を100回再送しても、二重記帳は0件で、確定記帳は1件。
func TestAcceptance_SameNotificationResent100Times_PostsOnce(t *testing.T) {
	l := newLedger(t)
	ctx := context.Background()
	p := l.payment("payment-notification-001", monthlyFee)

	first, err := l.store.PostJournalEntry(ctx, p)
	if err != nil {
		t.Fatal(err)
	}
	for i := 2; i <= 100; i++ {
		got, err := l.store.PostJournalEntry(ctx, p)
		if err != nil {
			t.Fatalf("resend #%d: %v", i, err)
		}
		if got != first {
			t.Fatalf("resend #%d returned entry %s, want the original %s", i, got, first)
		}
	}
	l.assertPosted(t, 1)
}

// 台帳 PRD: 同時に同じ取引を再送しても、記帳が一件分だけ反映される。
// Also records how concurrent duplicates are answered, which known-gaps.md describes.
func TestAcceptance_ConcurrentResends_PostOnce(t *testing.T) {
	l := newLedger(t)
	p := l.payment("payment-notification-002", monthlyFee)

	const senders = 100
	var (
		wg         sync.WaitGroup
		mu         sync.Mutex
		entryIDs   = map[string]int{}
		inProgress int
		unexpected []error
		start      = make(chan struct{})
	)
	for range senders {
		wg.Add(1)
		go func() {
			defer wg.Done()
			<-start
			id, err := l.store.PostJournalEntry(context.Background(), p)
			mu.Lock()
			defer mu.Unlock()
			switch {
			case err == nil:
				entryIDs[id]++
			case errors.Is(err, ledgercore.ErrIdempotencyInProgress):
				inProgress++
			default:
				unexpected = append(unexpected, err)
			}
		}()
	}
	close(start)
	wg.Wait()

	if len(unexpected) > 0 {
		t.Fatalf("unexpected errors: %v", unexpected)
	}
	if len(entryIDs) != 1 {
		t.Fatalf("successful senders saw %d different entries, want 1: %v", len(entryIDs), entryIDs)
	}
	t.Logf("of %d concurrent senders: %d replayed the same entry, %d were told to retry (in progress)",
		senders, senders-inProgress, inProgress)
	l.assertPosted(t, 1)
}

// 台帳 PRD（再送で二重計上を防ぐ）: 同じキーで内容が違う依頼は拒否し、記帳を増やさない。
func TestAcceptance_SameKeyDifferentPayload_IsRejected(t *testing.T) {
	l := newLedger(t)
	ctx := context.Background()
	if _, err := l.store.PostJournalEntry(ctx, l.payment("payment-notification-003", monthlyFee)); err != nil {
		t.Fatal(err)
	}
	_, err := l.store.PostJournalEntry(ctx, l.payment("payment-notification-003", 2*monthlyFee))
	if !errors.Is(err, ledgercore.ErrIdempotencyPayloadMismatch) {
		t.Fatalf("err = %v, want ErrIdempotencyPayloadMismatch", err)
	}
	l.assertPosted(t, 1)
}

// 台帳 PRD（取引の記録と残高を一貫させる）: 途中で失敗しても片側だけは残らない。
func TestAcceptance_FailedPosting_LeavesNoPartialRecord(t *testing.T) {
	l := newLedger(t)
	_, err := l.store.PostJournalEntry(context.Background(), l.payment("payment-notification-004", l.payerStarting+1))
	if !errors.Is(err, ledgercore.ErrInsufficientFunds) {
		t.Fatalf("err = %v, want ErrInsufficientFunds", err)
	}
	l.assertPosted(t, 0)
	if got := testdb.Count(t, l.pool, "idempotency_keys"); got != 0 {
		t.Errorf("idempotency keys = %d, want 0 (a failed attempt must not block a corrected retry)", got)
	}
}
