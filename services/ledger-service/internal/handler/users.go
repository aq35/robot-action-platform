package handler

import (
	"encoding/json"
	"errors"
	"net/http"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"

	"github.com/kazumahosobe/turbo-octo-funicular/pkg/authmw"
	"github.com/kazumahosobe/turbo-octo-funicular/pkg/authz"
	"github.com/kazumahosobe/turbo-octo-funicular/services/ledger-service/internal/access"
)

type User struct {
	ID          string    `json:"id"`
	CognitoSub  string    `json:"cognitoSub"`
	Email       string    `json:"email"`
	DisplayName string    `json:"displayName"`
	Status      string    `json:"status"`
	CreatedAt   time.Time `json:"createdAt"`
	UpdatedAt   time.Time `json:"updatedAt"`
}

type UserStore struct {
	pool     *pgxpool.Pool
	enforcer *authz.Enforcer
}

func NewUserStore(pool *pgxpool.Pool, enforcer *authz.Enforcer) *UserStore {
	return &UserStore{pool: pool, enforcer: enforcer}
}

const userColumns = "id, cognito_sub, email, display_name, status, created_at, updated_at"

func scanUser(row pgx.Row) (User, error) {
	var u User
	err := row.Scan(&u.ID, &u.CognitoSub, &u.Email, &u.DisplayName, &u.Status, &u.CreatedAt, &u.UpdatedAt)
	return u, err
}

func currentSub(r *http.Request) (string, bool) {
	claims, ok := authmw.ClaimsFromContext(r.Context())
	if !ok {
		return "", false
	}
	sub, ok := claims["sub"].(string)
	return sub, ok
}

// CreateMe creates (or updates the email on) the caller's own user profile.
func (s *UserStore) CreateMe(w http.ResponseWriter, r *http.Request) {
	claims, ok := authmw.ClaimsFromContext(r.Context())
	if !ok {
		http.Error(w, "unauthorized", http.StatusUnauthorized)
		return
	}
	sub, _ := claims["sub"].(string)
	email, _ := claims["email"].(string)

	var body struct {
		DisplayName string `json:"displayName"`
	}
	if r.Body != nil {
		_ = json.NewDecoder(r.Body).Decode(&body)
	}

	row := s.pool.QueryRow(r.Context(), `
		INSERT INTO users (cognito_sub, email, display_name)
		VALUES ($1, $2, $3)
		ON CONFLICT (cognito_sub) DO UPDATE SET email = EXCLUDED.email, updated_at = now()
		RETURNING `+userColumns, sub, email, body.DisplayName)

	u, err := scanUser(row)
	if err != nil {
		http.Error(w, "failed to create user", http.StatusInternalServerError)
		return
	}
	writeJSON(w, http.StatusCreated, u)
}

// GetMe returns the caller's own user profile.
func (s *UserStore) GetMe(w http.ResponseWriter, r *http.Request) {
	sub, ok := currentSub(r)
	if !ok {
		http.Error(w, "unauthorized", http.StatusUnauthorized)
		return
	}

	row := s.pool.QueryRow(r.Context(), `SELECT `+userColumns+` FROM users WHERE cognito_sub = $1`, sub)
	u, err := scanUser(row)
	if errors.Is(err, pgx.ErrNoRows) {
		http.Error(w, "not found", http.StatusNotFound)
		return
	}
	if err != nil {
		http.Error(w, "failed to fetch user", http.StatusInternalServerError)
		return
	}
	writeJSON(w, http.StatusOK, u)
}

// UpdateMe updates mutable fields on the caller's own user profile.
func (s *UserStore) UpdateMe(w http.ResponseWriter, r *http.Request) {
	sub, ok := currentSub(r)
	if !ok {
		http.Error(w, "unauthorized", http.StatusUnauthorized)
		return
	}

	var body struct {
		DisplayName string `json:"displayName"`
	}
	if err := json.NewDecoder(r.Body).Decode(&body); err != nil {
		http.Error(w, "invalid request body", http.StatusBadRequest)
		return
	}

	row := s.pool.QueryRow(r.Context(), `
		UPDATE users SET display_name = $1, updated_at = now()
		WHERE cognito_sub = $2
		RETURNING `+userColumns, body.DisplayName, sub)

	u, err := scanUser(row)
	if errors.Is(err, pgx.ErrNoRows) {
		http.Error(w, "not found", http.StatusNotFound)
		return
	}
	if err != nil {
		http.Error(w, "failed to update user", http.StatusInternalServerError)
		return
	}
	writeJSON(w, http.StatusOK, u)
}

// GetByID returns a user profile by its internal id. Callers may read their
// own profile; reading anyone else's needs the users:read_any permission
// (docs/adr/0015). A profile the caller may not read answers 404, the same as
// a missing one, so the endpoint does not reveal which ids exist.
func (s *UserStore) GetByID(w http.ResponseWriter, r *http.Request) {
	sub, ok := currentSub(r)
	if !ok {
		http.Error(w, "unauthorized", http.StatusUnauthorized)
		return
	}
	id := r.PathValue("id")

	row := s.pool.QueryRow(r.Context(), `SELECT `+userColumns+` FROM users WHERE id = $1`, id)
	u, err := scanUser(row)
	if errors.Is(err, pgx.ErrNoRows) {
		http.Error(w, "not found", http.StatusNotFound)
		return
	}
	if err != nil {
		http.Error(w, "failed to fetch user", http.StatusInternalServerError)
		return
	}
	if u.CognitoSub != sub {
		allowed, err := s.enforcer.Can(r.Context(), sub, access.ReadAnyProfile, "")
		if err != nil {
			http.Error(w, "failed to authorize", http.StatusInternalServerError)
			return
		}
		if !allowed {
			http.Error(w, "not found", http.StatusNotFound)
			return
		}
	}
	writeJSON(w, http.StatusOK, u)
}

func writeJSON(w http.ResponseWriter, status int, v any) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(status)
	_ = json.NewEncoder(w).Encode(v)
}
