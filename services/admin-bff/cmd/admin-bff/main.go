package main

import (
	"context"
	"log"
	"net/http"
	"os"
	"strings"
	"time"

	_ "go.uber.org/automaxprocs"

	"github.com/kazumahosobe/turbo-octo-funicular/pkg/adminpb/adminpbconnect"
	"github.com/kazumahosobe/turbo-octo-funicular/pkg/authmw"
	"github.com/kazumahosobe/turbo-octo-funicular/pkg/httpserver"
	"github.com/kazumahosobe/turbo-octo-funicular/pkg/observability"
	"github.com/kazumahosobe/turbo-octo-funicular/services/admin-bff/internal/adminserver"
	"github.com/kazumahosobe/turbo-octo-funicular/services/admin-bff/internal/reqctx"
	"github.com/kazumahosobe/turbo-octo-funicular/services/admin-bff/internal/userclient"
)

// requestTimeout bounds the whole admin.v1.AdminService call (including its
// call to user-service). Must be longer than userclient.callTimeout, giving
// slack for admin-bff's own work.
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

// withCORS lets a single browser origin read admin.v1.AdminService
// responses. It does not replace authmw.RequireAuth: a request without a
// valid Cognito JWT still gets 401 regardless of origin. origin is unset by
// default (ADMIN_UI_ORIGIN), which keeps today's behavior — no CORS headers
// at all, so only a same-origin or server-to-server caller can read a
// response. Never set this to "*"; a wildcard origin would let any page's
// script read a response if it ever got hold of a caller's bearer token.
func withCORS(origin string) func(http.Handler) http.Handler {
	return func(next http.Handler) http.Handler {
		if origin == "" {
			return next
		}
		return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			w.Header().Set("Access-Control-Allow-Origin", origin)
			w.Header().Set("Access-Control-Allow-Methods", "POST, OPTIONS")
			w.Header().Set("Access-Control-Allow-Headers", "Authorization, Content-Type, Connect-Protocol-Version")
			w.Header().Set("Vary", "Origin")
			if r.Method == http.MethodOptions {
				w.WriteHeader(http.StatusNoContent)
				return
			}
			next.ServeHTTP(w, r)
		})
	}
}

// routes wires admin-bff's HTTP endpoints. adminPath and admin are the
// authenticated admin.v1.AdminService handler and its mount path. Kept
// separate from main so tests can exercise the real routing.
func routes(readiness *httpserver.Readiness, adminPath string, admin http.Handler) *http.ServeMux {
	mux := http.NewServeMux()
	mux.HandleFunc("GET /health/live", httpserver.LiveHandler)
	mux.HandleFunc("GET /health/ready", readiness.Handler())
	mux.Handle(adminPath, admin)
	return mux
}

func main() {
	userServiceURL := os.Getenv("USER_SERVICE_URL")
	if userServiceURL == "" {
		log.Fatal("USER_SERVICE_URL must be set")
	}

	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()

	// MOCK_OIDC_ISSUER is for local testing only (see
	// examples/admin-bff-connect-rpc-demo): it points verification at a
	// self-hosted mock identity provider instead of Cognito. Unset by
	// default, so production behavior (real Cognito User Pool required) is
	// unchanged.
	var verifier *authmw.Verifier
	var err error
	if mockIssuer := os.Getenv("MOCK_OIDC_ISSUER"); mockIssuer != "" {
		verifier, err = authmw.NewJWTVerifierFromIssuer(ctx, mockIssuer)
	} else {
		region := os.Getenv("COGNITO_REGION")
		userPoolID := os.Getenv("COGNITO_USER_POOL_ID")
		if region == "" || userPoolID == "" {
			log.Fatal("COGNITO_REGION and COGNITO_USER_POOL_ID must be set")
		}
		verifier, err = authmw.NewJWTVerifier(ctx, region, userPoolID)
	}
	if err != nil {
		log.Fatalf("failed to initialize JWT verifier: %v", err)
	}

	adminPath, adminHandler := adminpbconnect.NewAdminServiceHandler(adminserver.New(userclient.New(userServiceURL)))
	admin := withCORS(os.Getenv("ADMIN_UI_ORIGIN"))(httpserver.TimeoutMiddleware(requestTimeout)(withBearerToken(authmw.RequireAuth(verifier)(adminHandler))))

	readiness := httpserver.NewReadiness()

	addr := ":8080"
	httpSrv := &http.Server{Addr: addr, Handler: observability.Middleware(observability.NewLogger("admin-bff"))(routes(readiness, adminPath, admin))}
	log.Printf("admin-bff listening on %s", addr)
	if err := httpserver.Run(httpSrv, readiness, 10*time.Second, 20*time.Second, nil); err != nil {
		log.Fatal(err)
	}
}
