// Package observability ties one user operation together across services
// with a request ID, and logs it as structured JSON (log/slog).
//
// Every incoming HTTP request gets an ID: the caller's X-Request-Id if it
// sent a well-formed one, otherwise a new random ID. The ID is returned in the
// response header, attached to every log line, and forwarded on outgoing HTTP
// calls (Propagate) and gRPC calls (UnaryClientInterceptor), so admin-bff's
// and ledger-service's logs for one operation share the same request_id.
// See docs/adr/0016-request-id-and-structured-logs.md.
package observability

import (
	"context"
	"crypto/rand"
	"encoding/hex"
	"log/slog"
	"net/http"
	"os"
	"regexp"
	"strings"
	"time"

	"google.golang.org/grpc"
	"google.golang.org/grpc/metadata"
)

// Header is the HTTP header (and, lower-cased, the gRPC metadata key) that carries the ID.
const Header = "X-Request-Id"

const metadataKey = "x-request-id"

type ctxKey struct{}

// Accept only short, plain IDs from callers so a client cannot inject log content.
var validID = regexp.MustCompile(`^[A-Za-z0-9._-]{1,64}$`)

// NewLogger returns the JSON logger every service uses, tagged with its name.
func NewLogger(service string) *slog.Logger {
	return slog.New(slog.NewJSONHandler(os.Stdout, nil)).With("service", service)
}

// NewID returns a random 128-bit request ID as 32 hex characters.
func NewID() string {
	b := make([]byte, 16)
	_, _ = rand.Read(b) // crypto/rand.Read never returns an error
	return hex.EncodeToString(b)
}

// WithRequestID returns a context carrying id.
func WithRequestID(ctx context.Context, id string) context.Context {
	return context.WithValue(ctx, ctxKey{}, id)
}

// RequestID returns the request ID in ctx, or "" if there is none.
func RequestID(ctx context.Context) string {
	id, _ := ctx.Value(ctxKey{}).(string)
	return id
}

func idFrom(candidate string) string {
	if validID.MatchString(candidate) {
		return candidate
	}
	return NewID()
}

// Logger returns base with the context's request ID attached.
func Logger(ctx context.Context, base *slog.Logger) *slog.Logger {
	if id := RequestID(ctx); id != "" {
		return base.With("request_id", id)
	}
	return base
}

type statusRecorder struct {
	http.ResponseWriter
	status int
}

func (r *statusRecorder) WriteHeader(code int) {
	r.status = code
	r.ResponseWriter.WriteHeader(code)
}

// Middleware assigns the request ID and writes one access log line per request.
// Health checks (/health/...) get an ID but are not logged: the load balancer
// polls them constantly and they would drown out real traffic.
func Middleware(logger *slog.Logger) func(http.Handler) http.Handler {
	return func(next http.Handler) http.Handler {
		return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			id := idFrom(r.Header.Get(Header))
			w.Header().Set(Header, id)
			ctx := WithRequestID(r.Context(), id)

			rec := &statusRecorder{ResponseWriter: w, status: http.StatusOK}
			start := time.Now()
			next.ServeHTTP(rec, r.WithContext(ctx))
			if strings.HasPrefix(r.URL.Path, "/health/") {
				return
			}
			Logger(ctx, logger).Info("http request",
				"method", r.Method,
				"path", r.URL.Path,
				"status", rec.status,
				"duration_ms", time.Since(start).Milliseconds(),
			)
		})
	}
}

// Propagate copies the context's request ID onto an outgoing HTTP request.
func Propagate(req *http.Request) {
	if id := RequestID(req.Context()); id != "" {
		req.Header.Set(Header, id)
	}
}

// UnaryServerInterceptor reads (or assigns) the request ID for incoming gRPC calls and logs each call.
func UnaryServerInterceptor(logger *slog.Logger) grpc.UnaryServerInterceptor {
	return func(ctx context.Context, req any, info *grpc.UnaryServerInfo, handler grpc.UnaryHandler) (any, error) {
		candidate := ""
		if md, ok := metadata.FromIncomingContext(ctx); ok {
			if values := md.Get(metadataKey); len(values) > 0 {
				candidate = values[0]
			}
		}
		ctx = WithRequestID(ctx, idFrom(candidate))

		start := time.Now()
		resp, err := handler(ctx, req)
		attrs := []any{"method", info.FullMethod, "duration_ms", time.Since(start).Milliseconds()}
		if err != nil {
			attrs = append(attrs, "error", err.Error())
		}
		Logger(ctx, logger).Info("grpc request", attrs...)
		return resp, err
	}
}

// UnaryClientInterceptor forwards the context's request ID on outgoing gRPC calls.
func UnaryClientInterceptor() grpc.UnaryClientInterceptor {
	return func(ctx context.Context, method string, req, reply any, cc *grpc.ClientConn, invoker grpc.UnaryInvoker, opts ...grpc.CallOption) error {
		if id := RequestID(ctx); id != "" {
			ctx = metadata.AppendToOutgoingContext(ctx, metadataKey, id)
		}
		return invoker(ctx, method, req, reply, cc, opts...)
	}
}
