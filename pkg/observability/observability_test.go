package observability

import (
	"bytes"
	"context"
	"encoding/json"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"testing"

	"google.golang.org/grpc"
	"google.golang.org/grpc/metadata"
)

func newTestLogger() (*slog.Logger, *bytes.Buffer) {
	var buf bytes.Buffer
	return slog.New(slog.NewJSONHandler(&buf, nil)), &buf
}

func lastLog(t *testing.T, buf *bytes.Buffer) map[string]any {
	t.Helper()
	lines := bytes.Split(bytes.TrimSpace(buf.Bytes()), []byte("\n"))
	var entry map[string]any
	if err := json.Unmarshal(lines[len(lines)-1], &entry); err != nil {
		t.Fatalf("log line is not JSON: %v", err)
	}
	return entry
}

func serve(t *testing.T, logger *slog.Logger, header string, next http.HandlerFunc) *httptest.ResponseRecorder {
	t.Helper()
	req := httptest.NewRequest(http.MethodGet, "/users/me", nil)
	if header != "" {
		req.Header.Set(Header, header)
	}
	rec := httptest.NewRecorder()
	Middleware(logger)(next).ServeHTTP(rec, req)
	return rec
}

func TestMiddleware_KeepsCallersIDInContextResponseAndLog(t *testing.T) {
	logger, buf := newTestLogger()
	var seen string
	rec := serve(t, logger, "abc-123", func(w http.ResponseWriter, r *http.Request) {
		seen = RequestID(r.Context())
		w.WriteHeader(http.StatusTeapot)
	})

	if seen != "abc-123" || rec.Header().Get(Header) != "abc-123" {
		t.Fatalf("context id %q, response header %q, want abc-123", seen, rec.Header().Get(Header))
	}
	entry := lastLog(t, buf)
	if entry["request_id"] != "abc-123" || entry["status"] != float64(http.StatusTeapot) || entry["path"] != "/users/me" {
		t.Fatalf("access log = %v", entry)
	}
}

func TestMiddleware_ReplacesMissingOrMalformedID(t *testing.T) {
	for _, header := range []string{"", "has spaces", "line\nbreak", string(make([]byte, 65))} {
		logger, _ := newTestLogger()
		rec := serve(t, logger, header, func(http.ResponseWriter, *http.Request) {})
		got := rec.Header().Get(Header)
		if got == header || !validID.MatchString(got) || len(got) != 32 {
			t.Errorf("header %q: got id %q, want a fresh 32-char id", header, got)
		}
	}
}

func TestMiddleware_DoesNotLogHealthChecks(t *testing.T) {
	logger, buf := newTestLogger()
	req := httptest.NewRequest(http.MethodGet, "/health/ready", nil)
	rec := httptest.NewRecorder()
	Middleware(logger)(http.HandlerFunc(func(http.ResponseWriter, *http.Request) {})).ServeHTTP(rec, req)
	if buf.Len() != 0 || rec.Header().Get(Header) == "" {
		t.Fatalf("health check logged %q (want nothing), id %q (want one)", buf.String(), rec.Header().Get(Header))
	}
}

func TestPropagate_SetsHeaderOnOutgoingRequest(t *testing.T) {
	ctx := WithRequestID(context.Background(), "abc-123")
	req, _ := http.NewRequestWithContext(ctx, http.MethodGet, "http://ledger/users/me", nil)
	Propagate(req)
	if got := req.Header.Get(Header); got != "abc-123" {
		t.Fatalf("outgoing header = %q", got)
	}
}

func TestGRPC_IDTravelsFromClientToServer(t *testing.T) {
	// Client side: the interceptor puts the context's ID into outgoing metadata.
	var outgoing metadata.MD
	invoker := func(ctx context.Context, _ string, _, _ any, _ *grpc.ClientConn, _ ...grpc.CallOption) error {
		outgoing, _ = metadata.FromOutgoingContext(ctx)
		return nil
	}
	ctx := WithRequestID(context.Background(), "abc-123")
	if err := UnaryClientInterceptor()(ctx, "/ledger.v1.LedgerService/GetBalance", nil, nil, nil, invoker); err != nil {
		t.Fatal(err)
	}

	// Server side: the interceptor reads it back into the handler's context and logs it.
	logger, buf := newTestLogger()
	var seen string
	handler := func(ctx context.Context, _ any) (any, error) {
		seen = RequestID(ctx)
		return nil, nil
	}
	info := &grpc.UnaryServerInfo{FullMethod: "/ledger.v1.LedgerService/GetBalance"}
	if _, err := UnaryServerInterceptor(logger)(metadata.NewIncomingContext(context.Background(), outgoing), nil, info, handler); err != nil {
		t.Fatal(err)
	}
	if seen != "abc-123" || lastLog(t, buf)["request_id"] != "abc-123" {
		t.Fatalf("server saw %q, log %v", seen, lastLog(t, buf))
	}
}
