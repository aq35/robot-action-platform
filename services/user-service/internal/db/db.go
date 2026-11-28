// Package db opens user-service's connection pool. The settings are copied
// from ledger-service on purpose: each service tunes its own pool against its
// own database (docs/adr/0005, docs/adr/0019).
package db

import (
	"context"
	"fmt"
	"time"

	"github.com/jackc/pgx/v5/pgxpool"
)

// Pool sizing is fixed and deliberately conservative: Aurora Serverless v2 at
// min capacity has a limited max_connections, and every service instance
// gets its own pool. Favor a few long-lived connections over many short-lived
// ones — frequent open/close ("connection churn") wastes capacity on
// authentication overhead for no throughput benefit.
const (
	maxConns        = 10
	minConns        = 2
	maxConnLifetime = 15 * time.Minute
	maxConnIdleTime = 5 * time.Minute
	// Detect a connection left dangling by an Aurora failover faster than
	// pgxpool's 1-minute default.
	healthCheckPeriod = 30 * time.Second

	// Applied as session defaults on every connection in the pool (part of
	// the timeout hierarchy — see docs/architecture/reliability-checklist.md Area 3):
	// a runaway query or a blocked lock fails fast instead of piling up.
	statementTimeout = "5000" // ms
	lockTimeout      = "2000" // ms
)

func Connect(ctx context.Context, databaseURL string) (*pgxpool.Pool, error) {
	cfg, err := pgxpool.ParseConfig(databaseURL)
	if err != nil {
		return nil, fmt.Errorf("parse database config: %w", err)
	}

	cfg.MaxConns = maxConns
	cfg.MinConns = minConns
	cfg.MaxConnLifetime = maxConnLifetime
	cfg.MaxConnIdleTime = maxConnIdleTime
	cfg.HealthCheckPeriod = healthCheckPeriod
	cfg.ConnConfig.RuntimeParams["statement_timeout"] = statementTimeout
	cfg.ConnConfig.RuntimeParams["lock_timeout"] = lockTimeout

	pool, err := pgxpool.NewWithConfig(ctx, cfg)
	if err != nil {
		return nil, fmt.Errorf("connect to database: %w", err)
	}
	if err := pool.Ping(ctx); err != nil {
		pool.Close()
		return nil, fmt.Errorf("ping database: %w", err)
	}
	return pool, nil
}
