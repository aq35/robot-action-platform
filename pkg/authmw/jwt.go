package authmw

import (
	"context"
	"fmt"
	"net/http"
	"strings"

	"github.com/MicahParks/keyfunc/v3"
	"github.com/golang-jwt/jwt/v5"
)

type ctxKey string

const claimsKey ctxKey = "claims"

// Verifier validates JWTs issued by a specific Cognito User Pool.
type Verifier struct {
	keyfunc jwt.Keyfunc
	issuer  string
}

// NewJWTVerifier fetches the User Pool's JWKS and keeps it refreshed in the background.
func NewJWTVerifier(ctx context.Context, region, userPoolID string) (*Verifier, error) {
	issuer := fmt.Sprintf("https://cognito-idp.%s.amazonaws.com/%s", region, userPoolID)
	return NewJWTVerifierFromIssuer(ctx, issuer)
}

// NewJWTVerifierFromIssuer builds a Verifier for any OIDC-compatible issuer,
// fetching its JWKS at <issuer>/.well-known/jwks.json. NewJWTVerifier wraps
// this with Cognito's issuer URL; local tooling can call this directly to
// verify against a self-hosted mock identity provider instead of Cognito
// (see examples/admin-bff-connect-rpc-demo). It performs the same real
// signature and issuer checks as the Cognito path — it does not weaken
// verification, only changes which issuer is trusted.
func NewJWTVerifierFromIssuer(ctx context.Context, issuer string) (*Verifier, error) {
	jwksURL := issuer + "/.well-known/jwks.json"

	kf, err := keyfunc.NewDefaultCtx(ctx, []string{jwksURL})
	if err != nil {
		return nil, fmt.Errorf("fetch JWKS from %s: %w", jwksURL, err)
	}

	return &Verifier{keyfunc: kf.Keyfunc, issuer: issuer}, nil
}

func (v *Verifier) Verify(tokenString string) (jwt.MapClaims, error) {
	claims := jwt.MapClaims{}
	token, err := jwt.ParseWithClaims(tokenString, claims, v.keyfunc,
		jwt.WithIssuer(v.issuer),
		jwt.WithValidMethods([]string{"RS256"}),
	)
	if err != nil || !token.Valid {
		return nil, fmt.Errorf("invalid token: %w", err)
	}
	return claims, nil
}

// RequireAuth wraps a handler, rejecting requests without a valid Cognito-issued bearer token.
func RequireAuth(v *Verifier) func(http.Handler) http.Handler {
	return func(next http.Handler) http.Handler {
		return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			tokenString, ok := strings.CutPrefix(r.Header.Get("Authorization"), "Bearer ")
			if !ok || tokenString == "" {
				http.Error(w, "missing bearer token", http.StatusUnauthorized)
				return
			}

			claims, err := v.Verify(tokenString)
			if err != nil {
				http.Error(w, "invalid token", http.StatusUnauthorized)
				return
			}

			next.ServeHTTP(w, r.WithContext(WithClaims(r.Context(), claims)))
		})
	}
}

// WithClaims returns a context carrying verified claims. RequireAuth uses it;
// tests use it to act as a signed-in user without a real token.
func WithClaims(ctx context.Context, claims jwt.MapClaims) context.Context {
	return context.WithValue(ctx, claimsKey, claims)
}

func ClaimsFromContext(ctx context.Context) (jwt.MapClaims, bool) {
	claims, ok := ctx.Value(claimsKey).(jwt.MapClaims)
	return claims, ok
}
