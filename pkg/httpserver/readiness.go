package httpserver

import (
	"net/http"
	"sync/atomic"
)

// Readiness is a thread-safe flag services flip to false while shutting
// down, combined with optional extra checks (e.g. "can I reach my
// database?"). ALB health checks should target Readiness.Handler, not
// LiveHandler — only a ready task should receive traffic.
type Readiness struct {
	ready  atomic.Bool
	checks []func() bool
}

// NewReadiness starts ready, and additionally requires every check to
// return true (e.g. a cheap DB ping) for the handler to report 200.
func NewReadiness(checks ...func() bool) *Readiness {
	r := &Readiness{checks: checks}
	r.ready.Store(true)
	return r
}

func (r *Readiness) Set(ready bool) {
	r.ready.Store(ready)
}

func (r *Readiness) Handler() http.HandlerFunc {
	return func(w http.ResponseWriter, req *http.Request) {
		if !r.ready.Load() {
			http.Error(w, "not ready", http.StatusServiceUnavailable)
			return
		}
		for _, check := range r.checks {
			if !check() {
				http.Error(w, "dependency not ready", http.StatusServiceUnavailable)
				return
			}
		}
		w.Write([]byte("ready"))
	}
}

// LiveHandler reports the process is up. It never checks dependencies —
// a flaky database should fail readiness, not get the task killed outright.
func LiveHandler(w http.ResponseWriter, r *http.Request) {
	w.Write([]byte("alive"))
}
