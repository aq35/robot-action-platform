package handler

import (
	"encoding/json"
	"net/http"

	"github.com/kazumahosobe/turbo-octo-funicular/pkg/authmw"
)

func Me(w http.ResponseWriter, r *http.Request) {
	claims, ok := authmw.ClaimsFromContext(r.Context())
	if !ok {
		http.Error(w, "unauthorized", http.StatusUnauthorized)
		return
	}

	w.Header().Set("Content-Type", "application/json")
	json.NewEncoder(w).Encode(map[string]any{
		"sub":   claims["sub"],
		"email": claims["email"],
	})
}
