// Package testdb gives integration tests their own migrated, empty Postgres
// database. Tests that use it are skipped unless LEDGER_TEST_DATABASE_URL is
// set; CI sets it (.github/workflows/ci-ledger-integration.yml). Locally:
//
//	docker run --rm -d -p 5432:5432 -e POSTGRES_PASSWORD=postgres postgres:16.4
//	export LEDGER_TEST_DATABASE_URL='postgres://postgres:postgres@localhost:5432/postgres?sslmode=disable'
//	go test ./...
//
// Each call creates a fresh database (dropped on cleanup), so packages can run
// in parallel against one server without seeing each other's rows.
package testdb

import (
	"context"
	"fmt"
	"net/url"
	"os"
	"sync/atomic"
	"testing"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"

	"github.com/kazumahosobe/turbo-octo-funicular/services/ledger-service/internal/migrations"
)

// EnvVar names the server to create test databases on.
const EnvVar = "LEDGER_TEST_DATABASE_URL"

var counter atomic.Int64

// Open returns a pool on a new database with all migrations applied.
func Open(t testing.TB) *pgxpool.Pool {
	t.Helper()
	base := os.Getenv(EnvVar)
	if base == "" {
		t.Skipf("%s is not set; skipping integration test", EnvVar)
	}
	ctx := context.Background()

	admin, err := pgx.Connect(ctx, base)
	if err != nil {
		t.Fatalf("connect to %s: %v", EnvVar, err)
	}
	name := fmt.Sprintf("ledger_test_%d_%d_%d", os.Getpid(), time.Now().UnixNano(), counter.Add(1))
	if _, err := admin.Exec(ctx, "CREATE DATABASE "+name); err != nil {
		t.Fatalf("create database: %v", err)
	}

	u, err := url.Parse(base)
	if err != nil {
		t.Fatalf("parse %s: %v", EnvVar, err)
	}
	u.Path = "/" + name
	if err := migrations.Up(u.String()); err != nil {
		t.Fatalf("apply migrations: %v", err)
	}

	pool, err := pgxpool.New(ctx, u.String())
	if err != nil {
		t.Fatalf("open pool: %v", err)
	}
	t.Cleanup(func() {
		pool.Close()
		_, _ = admin.Exec(ctx, "DROP DATABASE IF EXISTS "+name+" WITH (FORCE)")
		_ = admin.Close(ctx)
	})
	return pool
}

// CreateUser inserts a user profile and returns its id.
func CreateUser(t testing.TB, pool *pgxpool.Pool, cognitoSub string) string {
	t.Helper()
	var id string
	err := pool.QueryRow(context.Background(), `
		INSERT INTO users (cognito_sub, email, display_name) VALUES ($1, $1 || '@example.com', $1) RETURNING id
	`, cognitoSub).Scan(&id)
	if err != nil {
		t.Fatalf("create user: %v", err)
	}
	return id
}

// SetBalance sets an account balance directly. Test setup only: production
// code moves money exclusively through journal entries.
func SetBalance(t testing.TB, pool *pgxpool.Pool, accountID string, minorUnits int64) {
	t.Helper()
	if _, err := pool.Exec(context.Background(),
		`UPDATE accounts SET balance_minor_units = $1 WHERE id = $2`, minorUnits, accountID); err != nil {
		t.Fatalf("set balance: %v", err)
	}
}

// Count returns the number of rows in a table.
func Count(t testing.TB, pool *pgxpool.Pool, table string) int {
	t.Helper()
	var n int
	if err := pool.QueryRow(context.Background(), "SELECT count(*) FROM "+pgx.Identifier{table}.Sanitize()).Scan(&n); err != nil {
		t.Fatalf("count %s: %v", table, err)
	}
	return n
}
