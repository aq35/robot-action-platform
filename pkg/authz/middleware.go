package authz

import (
	"net/http"

	"github.com/kazumahosobe/turbo-octo-funicular/pkg/authmw"
)

// RequirePermission wraps a handler, rejecting requests whose caller lacks
// permission. It must run inside authmw.RequireAuth (so verified claims are
// already in context) — it does not itself verify the JWT.
func RequirePermission(enforcer *Enforcer, permission string) func(http.Handler) http.Handler {
	return func(next http.Handler) http.Handler {
		return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			claims, ok := authmw.ClaimsFromContext(r.Context())
			if !ok {
				http.Error(w, "unauthorized", http.StatusUnauthorized)
				return
			}
			sub, _ := claims["sub"].(string)

			allowed, err := enforcer.Can(r.Context(), sub, permission, "")
			if err != nil {
				http.Error(w, "authorization check failed", http.StatusInternalServerError)
				return
			}
			if !allowed {
				http.Error(w, "forbidden", http.StatusForbidden)
				return
			}

			next.ServeHTTP(w, r)
		})
	}
}
