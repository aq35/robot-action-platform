package httpserver

import (
	"net/http"
	"time"
)

// TimeoutMiddleware bounds how long a handler may run — one layer of the
// timeout hierarchy (ALB -> BFF -> internal service -> DB); each layer
// should use a shorter budget than the one that calls it.
func TimeoutMiddleware(d time.Duration) func(http.Handler) http.Handler {
	return func(next http.Handler) http.Handler {
		return http.TimeoutHandler(next, d, "request timed out")
	}
}
