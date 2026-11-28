// user-service owns user profiles: the personal data (email, display name)
// that used to live inside ledger-service. It is the only service with a
// public HTTP API for profiles; the ledger refers to users by opaque id only
// (docs/adr/0019).
package main

import (
	"context"
	"fmt"
	"log"
	"net/http"
	"net/url"
	"os"
	"time"

	_ "go.uber.org/automaxprocs"

	"github.com/kazumahosobe/turbo-octo-funicular/pkg/authmw"
	"github.com/kazumahosobe/turbo-octo-funicular/pkg/httpserver"
	"github.com/kazumahosobe/turbo-octo-funicular/pkg/observability"
	"github.com/kazumahosobe/turbo-octo-funicular/services/user-service/internal/access"
	"github.com/kazumahosobe/turbo-octo-funicular/services/user-service/internal/db"
	"github.com/kazumahosobe/turbo-octo-funicular/services/user-service/internal/handler"
	"github.com/kazumahosobe/turbo-octo-funicular/services/user-service/internal/migrations"
)

// httpRequestTimeout bounds each request (including its DB calls). admin-bff
// budgets 5s for its call here (services/admin-bff/internal/userclient), and
// the DB's statement_timeout is 5s (internal/db).
const httpRequestTimeout = 5 * time.Second

func databaseURL(forMigration bool) string {
	u := url.URL{
		Scheme: "postgres",
		User:   url.UserPassword(os.Getenv("DB_USER"), os.Getenv("DB_PASSWORD")),
		Host:   fmt.Sprintf("%s:%s", os.Getenv("DB_HOST"), os.Getenv("DB_PORT")),
		Path:   "/" + os.Getenv("DB_NAME"),
	}
	q := u.Query()
	q.Set("sslmode", "require")
	if forMigration {
		// Fail the migration fast instead of blocking production queries
		// behind a DDL lock (docs/architecture/reliability-checklist.md Area 3).
		q.Set("lock_timeout", "2000")
	}
	u.RawQuery = q.Encode()
	return u.String()
}

func main() {
	// `user-service migrate` applies pending migrations and exits; the release
	// pipeline's Migrate stage runs this same image (docs/adr/0004).
	if len(os.Args) > 1 && os.Args[1] == "migrate" {
		if err := migrations.Up(databaseURL(true)); err != nil {
			log.Fatalf("migration failed: %v", err)
		}
		log.Println("migrations applied")
		return
	}

	region := os.Getenv("COGNITO_REGION")
	userPoolID := os.Getenv("COGNITO_USER_POOL_ID")
	if region == "" || userPoolID == "" {
		log.Fatal("COGNITO_REGION and COGNITO_USER_POOL_ID must be set")
	}

	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()

	verifier, err := authmw.NewJWTVerifier(ctx, region, userPoolID)
	if err != nil {
		log.Fatalf("failed to initialize JWT verifier: %v", err)
	}

	pool, err := db.Connect(ctx, databaseURL(false))
	if err != nil {
		log.Fatalf("failed to connect to database: %v", err)
	}

	enforcer, err := access.NewEnforcer()
	if err != nil {
		log.Fatalf("failed to load authorization policy: %v", err)
	}
	users := handler.NewUserStore(pool, enforcer)

	readiness := httpserver.NewReadiness(func() bool {
		pingCtx, cancel := context.WithTimeout(context.Background(), 2*time.Second)
		defer cancel()
		return pool.Ping(pingCtx) == nil
	})

	timeout := httpserver.TimeoutMiddleware(httpRequestTimeout)
	auth := authmw.RequireAuth(verifier)

	mux := http.NewServeMux()
	mux.HandleFunc("GET /health/live", httpserver.LiveHandler)
	mux.HandleFunc("GET /health/ready", readiness.Handler())
	mux.Handle("POST /users/me", timeout(auth(http.HandlerFunc(users.CreateMe))))
	mux.Handle("GET /users/me", timeout(auth(http.HandlerFunc(users.GetMe))))
	mux.Handle("PATCH /users/me", timeout(auth(http.HandlerFunc(users.UpdateMe))))
	mux.Handle("GET /users/{id}", timeout(auth(http.HandlerFunc(users.GetByID))))

	addr := ":8080"
	httpSrv := &http.Server{Addr: addr, Handler: observability.Middleware(observability.NewLogger("user-service"))(mux)}
	log.Printf("user-service listening on %s", addr)
	if err := httpserver.Run(httpSrv, readiness, 10*time.Second, 20*time.Second, pool.Close); err != nil {
		log.Fatal(err)
	}
}
