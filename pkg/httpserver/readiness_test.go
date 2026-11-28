package httpserver

import (
	"net/http"
	"net/http/httptest"
	"sync/atomic"
	"testing"
)

func readyStatus(r *Readiness) int {
	rec := httptest.NewRecorder()
	r.Handler()(rec, httptest.NewRequest(http.MethodGet, "/health/ready", nil))
	return rec.Code
}

// ledger-service relies on this: when its gRPC server stops, one check turns
// false and the task must stop receiving traffic even though HTTP still works.
func TestReadiness_FailsWhenAnyCheckFails(t *testing.T) {
	var dbOK, grpcServing atomic.Bool
	dbOK.Store(true)
	grpcServing.Store(true)
	r := NewReadiness(dbOK.Load, grpcServing.Load)

	if got := readyStatus(r); got != http.StatusOK {
		t.Fatalf("all checks pass: status %d, want 200", got)
	}
	grpcServing.Store(false)
	if got := readyStatus(r); got != http.StatusServiceUnavailable {
		t.Fatalf("one check fails: status %d, want 503", got)
	}
}

func TestReadiness_FailsWhileShuttingDown(t *testing.T) {
	r := NewReadiness()
	r.Set(false)
	if got := readyStatus(r); got != http.StatusServiceUnavailable {
		t.Fatalf("after Set(false): status %d, want 503", got)
	}
}
