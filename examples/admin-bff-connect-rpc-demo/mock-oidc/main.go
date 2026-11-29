// mock-oidc is a throwaway, self-signed OIDC-shaped identity provider for
// local testing only (see ../README.md). It is a standalone Go module with
// no dependency on this repo's code or on golang-jwt — it builds the token
// by hand so there is nothing here that could be mistaken for, or reused
// as, production code. Never deploy this; it issues a token for any email
// asked for, with no password and no real identity check.
package main

import (
	"crypto"
	"crypto/rand"
	"crypto/rsa"
	"crypto/sha256"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"log"
	"math/big"
	"net/http"
	"os"
	"time"
)

const keyID = "mock-key-1"

func b64url(b []byte) string {
	return base64.RawURLEncoding.EncodeToString(b)
}

func mint(key *rsa.PrivateKey, issuer, sub, email string) (string, error) {
	header := b64url(mustJSON(map[string]string{"alg": "RS256", "typ": "JWT", "kid": keyID}))
	now := time.Now()
	payload := b64url(mustJSON(map[string]any{
		"iss":   issuer,
		"sub":   sub,
		"email": email,
		"iat":   now.Unix(),
		"exp":   now.Add(1 * time.Hour).Unix(),
	}))
	signingInput := header + "." + payload
	hashed := sha256.Sum256([]byte(signingInput))
	sig, err := rsa.SignPKCS1v15(rand.Reader, key, crypto.SHA256, hashed[:])
	if err != nil {
		return "", fmt.Errorf("sign: %w", err)
	}
	return signingInput + "." + b64url(sig), nil
}

func mustJSON(v any) []byte {
	b, err := json.Marshal(v)
	if err != nil {
		panic(err)
	}
	return b
}

func jwks(key *rsa.PublicKey) map[string]any {
	// RFC 7518 JWK: n and e are base64url, unsigned big-endian.
	return map[string]any{
		"keys": []map[string]string{{
			"kty": "RSA",
			"kid": keyID,
			"use": "sig",
			"alg": "RS256",
			"n":   b64url(key.N.Bytes()),
			"e":   b64url(big.NewInt(int64(key.E)).Bytes()),
		}},
	}
}

func withCORS(origin string, next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Access-Control-Allow-Origin", origin)
		w.Header().Set("Access-Control-Allow-Methods", "GET, OPTIONS")
		if r.Method == http.MethodOptions {
			w.WriteHeader(http.StatusNoContent)
			return
		}
		next.ServeHTTP(w, r)
	})
}

func main() {
	issuer := os.Getenv("MOCK_OIDC_ISSUER")
	if issuer == "" {
		issuer = "http://localhost:9091"
	}
	uiOrigin := os.Getenv("MOCK_OIDC_UI_ORIGIN")
	if uiOrigin == "" {
		uiOrigin = "http://localhost:5500"
	}

	key, err := rsa.GenerateKey(rand.Reader, 2048)
	if err != nil {
		log.Fatalf("generate key: %v", err)
	}

	mux := http.NewServeMux()
	mux.HandleFunc("GET /.well-known/jwks.json", func(w http.ResponseWriter, r *http.Request) {
		json.NewEncoder(w).Encode(jwks(&key.PublicKey))
	})
	mux.HandleFunc("GET /mint", func(w http.ResponseWriter, r *http.Request) {
		sub := r.URL.Query().Get("sub")
		if sub == "" {
			sub = "demo-user-123"
		}
		email := r.URL.Query().Get("email")
		if email == "" {
			email = "demo@example.com"
		}
		token, err := mint(key, issuer, sub, email)
		if err != nil {
			http.Error(w, err.Error(), http.StatusInternalServerError)
			return
		}
		json.NewEncoder(w).Encode(map[string]string{"id_token": token})
	})

	addr := ":9091"
	log.Printf("mock-oidc listening on %s (issuer=%s)", addr, issuer)
	log.Fatal(http.ListenAndServe(addr, withCORS(uiOrigin, mux)))
}
