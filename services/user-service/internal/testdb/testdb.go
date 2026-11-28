// Package testdb gives integration tests their own migrated, empty Postgres
// database. Tests that use it are skipped unless USER_TEST_DATABASE_URL is
// set; CI sets it (.github/workflows/ci-integration.yml). Locally:
//
//	docker run --rm -d -p 5432:5432 -e POSTGRES_PASSWORD=postgres postgres:16.4
//	export USER_TEST_DATABASE_URL='postgres://postgres:postgres@localhost:5432/postgres?sslmode=disable'
//	go test ./...
//
// Each call creates a fresh database (dropped on cleanup).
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

	"github.com/kazumahosobe/turbo-octo-funicular/services/user-service/internal/migrations"
)

// EnvVar names the server to create test databases on.
const EnvVar = "USER_TEST_DATABASE_URL"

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
	name := fmt.Sprintf("user_test_%d_%d_%d", os.Getpid(), time.Now().UnixNano(), counter.Add(1))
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
