package migrations_test

import (
	"context"
	"os"
	"strings"
	"testing"

	"github.com/golang-migrate/migrate/v4"
	"github.com/golang-migrate/migrate/v4/source/iofs"

	"github.com/kazumahosobe/turbo-octo-funicular/services/ledger-service/internal/testdb"
)

func TestProfileSplitRefusesToDropExistingProfiles(t *testing.T) {
	pool := testdb.Open(t)
	source, err := iofs.New(os.DirFS("."), ".")
	if err != nil {
		t.Fatal(err)
	}
	migrator, err := migrate.NewWithSourceInstance("iofs", source, pool.Config().ConnString())
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { migrator.Close() })
	if err := migrator.Steps(-1); err != nil {
		t.Fatal(err)
	}

	ctx := context.Background()
	if _, err := pool.Exec(ctx, "INSERT INTO users (cognito_sub, email) VALUES ('test-profile', 'profile@example.invalid')"); err != nil {
		t.Fatal(err)
	}

	if err := migrator.Up(); err == nil || !strings.Contains(err.Error(), "users table is not empty") {
		t.Fatalf("expected a non-empty profile table to block migration, got %v", err)
	}
	if count := testdb.Count(t, pool, "users"); count != 1 {
		t.Fatalf("count after rejected migration = %d, want 1", count)
	}
}
