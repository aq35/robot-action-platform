package main

import (
	"context"
	"fmt"
	"log"
	"net"
	"net/http"
	"net/url"
	"os"
	"sync/atomic"
	"time"

	_ "go.uber.org/automaxprocs"
	"google.golang.org/grpc"

	"github.com/kazumahosobe/turbo-octo-funicular/pkg/authmw"
	"github.com/kazumahosobe/turbo-octo-funicular/pkg/httpserver"
	"github.com/kazumahosobe/turbo-octo-funicular/pkg/ledgerpb"
	"github.com/kazumahosobe/turbo-octo-funicular/pkg/observability"
	"github.com/kazumahosobe/turbo-octo-funicular/services/ledger-service/internal/access"
	"github.com/kazumahosobe/turbo-octo-funicular/services/ledger-service/internal/db"
	"github.com/kazumahosobe/turbo-octo-funicular/services/ledger-service/internal/grpcserver"
	"github.com/kazumahosobe/turbo-octo-funicular/services/ledger-service/internal/handler"
	"github.com/kazumahosobe/turbo-octo-funicular/services/ledger-service/internal/ledgercore"
	"github.com/kazumahosobe/turbo-octo-funicular/services/ledger-service/internal/migrations"
)

// httpRequestTimeout and grpcRequestTimeout are this service's slice of the
// timeout hierarchy: admin-bff budgets 5s for its call here (see
// services/admin-bff/internal/ledgerclient), so the HTTP side must resolve
// well inside that. The internal gRPC side gets its own, tighter budget.
const (
	httpRequestTimeout = 5 * time.Second
	grpcRequestTimeout = 3 * time.Second
)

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

func timeoutInterceptor(d time.Duration) grpc.UnaryServerInterceptor {
	return func(
		ctx context.Context,
		req any,
		info *grpc.UnaryServerInfo,
		handler grpc.UnaryHandler,
	) (any, error) {
		ctx, cancel := context.WithTimeout(ctx, d)
		defer cancel()
		return handler(ctx, req)
	}
}

func main() {
	// `ledger-service migrate` applies pending migrations and exits; this is
	// how the release pipeline's Migrate stage runs this same image.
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
	store := ledgercore.NewStore(pool)

	// NOTE: readiness also requires the gRPC server to be serving. HTTP and gRPC
	// share one task, so a dead gRPC server behind a healthy HTTP check would
	// leave ECS routing to a task that cannot post entries.
	var grpcServing atomic.Bool
	readiness := httpserver.NewReadiness(
		func() bool {
			pingCtx, cancel := context.WithTimeout(context.Background(), 2*time.Second)
			defer cancel()
			return pool.Ping(pingCtx) == nil
		},
		grpcServing.Load,
	)

	timeout := httpserver.TimeoutMiddleware(httpRequestTimeout)

	mux := http.NewServeMux()
	mux.HandleFunc("GET /health/live", httpserver.LiveHandler)
	mux.HandleFunc("GET /health/ready", readiness.Handler())
	mux.Handle("POST /users/me", timeout(authmw.RequireAuth(verifier)(http.HandlerFunc(users.CreateMe))))
	mux.Handle("GET /users/me", timeout(authmw.RequireAuth(verifier)(http.HandlerFunc(users.GetMe))))
	mux.Handle("PATCH /users/me", timeout(authmw.RequireAuth(verifier)(http.HandlerFunc(users.UpdateMe))))
	mux.Handle("GET /users/{id}", timeout(authmw.RequireAuth(verifier)(http.HandlerFunc(users.GetByID))))

	// Internal-only ledger.v1.LedgerService (see docs/adr/0006): a separate
	// port from the public HTTP API above. Nothing currently restricts who
	// can reach it at the network level — that's done at the infra layer
	// (security group / internal listener) once something actually calls it.
	logger := observability.NewLogger("ledger-service")
	grpcServer := grpc.NewServer(grpc.ChainUnaryInterceptor(
		observability.UnaryServerInterceptor(logger),
		timeoutInterceptor(grpcRequestTimeout),
	))
	ledgerpb.RegisterLedgerServiceServer(grpcServer, grpcserver.New(store))
	grpcAddr := ":9090"
	lis, err := net.Listen("tcp", grpcAddr)
	if err != nil {
		log.Fatalf("failed to listen on %s: %v", grpcAddr, err)
	}
	grpcServing.Store(true)
	go func() {
		log.Printf("ledger-service gRPC listening on %s", grpcAddr)
		err := grpcServer.Serve(lis)
		grpcServing.Store(false) // fail readiness so ECS replaces this task
		if err != nil {
			log.Printf("grpc server stopped: %v", err)
		}
	}()

	addr := ":8080"
	httpSrv := &http.Server{Addr: addr, Handler: observability.Middleware(logger)(mux)}
	log.Printf("ledger-service listening on %s", addr)
	err = httpserver.Run(httpSrv, readiness, 10*time.Second, 20*time.Second, func() {
		grpcServer.GracefulStop()
		pool.Close()
	})
	if err != nil {
		log.Fatal(err)
	}
}
