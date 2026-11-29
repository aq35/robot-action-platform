package main

import (
	"net/http"
	"net/http/httptest"
	"testing"

	"github.com/kazumahosobe/turbo-octo-funicular/pkg/httpserver"
)

// Regression guard for the closed known-gaps.md gap "GraphQL Playground が
// 有効": GraphQL is gone (ADR 0029), so nothing should ever be served at "/".
func TestRoutes_RootIsNotServed(t *testing.T) {
	mux := routes(httpserver.NewReadiness(), "/admin.v1.AdminService/", http.NotFoundHandler())

	rec := httptest.NewRecorder()
	mux.ServeHTTP(rec, httptest.NewRequest(http.MethodGet, "/", nil))

	if rec.Code != http.StatusNotFound {
		t.Fatalf("GET / returned %d, want 404 (no UI should ever be served here)", rec.Code)
	}
}

// The authenticated admin.v1.AdminService handler must stay wired at its
// mount path.
func TestRoutes_AdminGoesToTheGivenHandler(t *testing.T) {
	called := false
	mux := routes(httpserver.NewReadiness(), "/admin.v1.AdminService/", http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) { called = true }))

	mux.ServeHTTP(httptest.NewRecorder(), httptest.NewRequest(http.MethodPost, "/admin.v1.AdminService/GetMe", nil))

	if !called {
		t.Fatal("/admin.v1.AdminService/GetMe did not reach the admin handler")
	}
}
