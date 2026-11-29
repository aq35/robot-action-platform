// Package db opens user-service's connection pool. The settings are copied
// from ledger-service on purpose: each service tunes its own pool against its
// own database (docs/adr/0005, docs/adr/0019).
package db

import (
	"context"
	"errors"
	"fmt"
	"math/rand/v2"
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

	// Bounds a single TCP connection attempt, separate from the ping-retry
	// budget below and from the caller's own ctx deadline.
	connectTimeout = 5 * time.Second

	// Retry budget for the startup ping only: Aurora Serverless v2 can be
	// paused and take time to resume, and a failover briefly leaves no
	// writer to reach. How long a real pause/failover takes is unmeasured
	// (docs/architecture/known-gaps.md, ADR 0012) — this bounds the retry
	// loop itself, not that real-world duration. Still capped by ctx's own
	// deadline, whichever is shorter.
	pingRetryBaseDelay = 200 * time.Millisecond
	pingRetryMaxDelay  = 2 * time.Second
	pingMaxAttempts    = 5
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
	cfg.ConnConfig.ConnectTimeout = connectTimeout
	cfg.ConnConfig.RuntimeParams["statement_timeout"] = statementTimeout
	cfg.ConnConfig.RuntimeParams["lock_timeout"] = lockTimeout

	pool, err := pgxpool.NewWithConfig(ctx, cfg)
	if err != nil {
		return nil, fmt.Errorf("connect to database: %w", err)
	}
	if err := pingWithRetry(ctx, pool); err != nil {
		pool.Close()
		return nil, fmt.Errorf("ping database: %w", err)
	}
	return pool, nil
}

// pingWithRetry retries a failed ping with exponential backoff and full
// jitter, so that concurrently starting tasks don't all retry in lockstep
// against a database that is still resuming.
func pingWithRetry(ctx context.Context, pool *pgxpool.Pool) error {
	delay := pingRetryBaseDelay
	var lastErr error
	for attempt := 1; attempt <= pingMaxAttempts; attempt++ {
		lastErr = pool.Ping(ctx)
		if lastErr == nil {
			return nil
		}
		if attempt == pingMaxAttempts {
			break
		}
		select {
		case <-time.After(time.Duration(rand.Int64N(int64(delay)))):
		case <-ctx.Done():
			return errors.Join(lastErr, ctx.Err())
		}
		delay = min(delay*2, pingRetryMaxDelay)
	}
	return lastErr
}
