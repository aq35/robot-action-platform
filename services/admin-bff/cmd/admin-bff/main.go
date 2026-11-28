package main

import (
	"context"
	"log"
	"net/http"
	"os"
	"strings"
	"time"

	"github.com/99designs/gqlgen/graphql/handler"
	"github.com/99designs/gqlgen/graphql/handler/extension"
	"github.com/99designs/gqlgen/graphql/handler/lru"
	"github.com/99designs/gqlgen/graphql/handler/transport"
	"github.com/99designs/gqlgen/graphql/playground"
	"github.com/vektah/gqlparser/v2/ast"
	_ "go.uber.org/automaxprocs"

	"github.com/kazumahosobe/turbo-octo-funicular/pkg/authmw"
	"github.com/kazumahosobe/turbo-octo-funicular/pkg/httpserver"
	"github.com/kazumahosobe/turbo-octo-funicular/pkg/observability"
	"github.com/kazumahosobe/turbo-octo-funicular/services/admin-bff/graph"
	"github.com/kazumahosobe/turbo-octo-funicular/services/admin-bff/internal/ledgerclient"
	"github.com/kazumahosobe/turbo-octo-funicular/services/admin-bff/internal/reqctx"
)

// requestTimeout bounds the whole /query request (GraphQL resolution,
// including its call to ledger-service). Must be longer than
// ledgerclient.callTimeout, giving slack for admin-bff's own work.
const requestTimeout = 8 * time.Second

// withBearerToken stashes the raw Authorization header in context (for
// forwarding to other services) ahead of authmw.RequireAuth, which verifies
// it and attaches the decoded claims separately.
func withBearerToken(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		token, _ := strings.CutPrefix(r.Header.Get("Authorization"), "Bearer ")
		next.ServeHTTP(w, r.WithContext(reqctx.WithBearerToken(r.Context(), token)))
	})
}

// routes wires admin-bff's HTTP endpoints. query is the authenticated GraphQL
// handler. Kept separate from main so tests can exercise the real routing.
func routes(readiness *httpserver.Readiness, query http.Handler) *http.ServeMux {
	mux := http.NewServeMux()
	mux.HandleFunc("GET /health/live", httpserver.LiveHandler)
	mux.HandleFunc("GET /health/ready", readiness.Handler())
	// Dev convenience; consider disabling the playground in production.
	// Tracked in docs/architecture/known-gaps.md (TestKnownGap_PlaygroundIsServedAtRoot).
	// "/{$}" matches only the root path. A bare "GET /" would conflict with
	// "/query" under Go 1.22+ routing and panic at startup.
	mux.Handle("GET /{$}", playground.Handler("Admin BFF GraphQL playground", "/query"))
	mux.Handle("/query", query)
	return mux
}

func main() {
	region := os.Getenv("COGNITO_REGION")
	userPoolID := os.Getenv("COGNITO_USER_POOL_ID")
	if region == "" || userPoolID == "" {
		log.Fatal("COGNITO_REGION and COGNITO_USER_POOL_ID must be set")
	}
	ledgerServiceURL := os.Getenv("LEDGER_SERVICE_URL")
	if ledgerServiceURL == "" {
		log.Fatal("LEDGER_SERVICE_URL must be set")
	}

	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()

	verifier, err := authmw.NewJWTVerifier(ctx, region, userPoolID)
	if err != nil {
		log.Fatalf("failed to initialize JWT verifier: %v", err)
	}

	resolver := &graph.Resolver{LedgerClient: ledgerclient.New(ledgerServiceURL)}
	srv := handler.New(graph.NewExecutableSchema(graph.Config{Resolvers: resolver}))
	srv.AddTransport(transport.Options{})
	srv.AddTransport(transport.GET{})
	srv.AddTransport(transport.POST{})
	srv.SetQueryCache(lru.New[*ast.QueryDocument](1000))
	srv.Use(extension.Introspection{})
	srv.Use(extension.AutomaticPersistedQuery{Cache: lru.New[string](100)})

	readiness := httpserver.NewReadiness()
	query := httpserver.TimeoutMiddleware(requestTimeout)(withBearerToken(authmw.RequireAuth(verifier)(srv)))

	addr := ":8080"
	httpSrv := &http.Server{Addr: addr, Handler: observability.Middleware(observability.NewLogger("admin-bff"))(routes(readiness, query))}
	log.Printf("admin-bff listening on %s", addr)
	if err := httpserver.Run(httpSrv, readiness, 10*time.Second, 20*time.Second, nil); err != nil {
		log.Fatal(err)
	}
}
