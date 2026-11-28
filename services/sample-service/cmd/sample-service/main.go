package main

import (
	"context"
	"log"
	"net/http"
	"os"
	"time"

	_ "go.uber.org/automaxprocs"

	"github.com/kazumahosobe/turbo-octo-funicular/pkg/authmw"
	"github.com/kazumahosobe/turbo-octo-funicular/pkg/httpserver"
	"github.com/kazumahosobe/turbo-octo-funicular/pkg/observability"
	"github.com/kazumahosobe/turbo-octo-funicular/services/sample-service/internal/handler"
)

func main() {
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

	readiness := httpserver.NewReadiness()

	mux := http.NewServeMux()
	mux.HandleFunc("GET /health/live", httpserver.LiveHandler)
	mux.HandleFunc("GET /health/ready", readiness.Handler())
	mux.Handle("GET /me", authmw.RequireAuth(verifier)(http.HandlerFunc(handler.Me)))

	addr := ":8080"
	srv := &http.Server{Addr: addr, Handler: observability.Middleware(observability.NewLogger("sample-service"))(mux)}
	log.Printf("sample-service listening on %s", addr)
	if err := httpserver.Run(srv, readiness, 10*time.Second, 20*time.Second, nil); err != nil {
		log.Fatal(err)
	}
}
