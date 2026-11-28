package main

// Known gaps as executable tests (docs/architecture/known-gaps.md).
// The test asserts the gap STILL EXISTS. When the gap is closed it fails on
// purpose: delete the row in known-gaps.md and turn the test around.

import (
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	"github.com/kazumahosobe/turbo-octo-funicular/pkg/httpserver"
)

// known-gaps.md「GraphQL Playground が有効」
func TestKnownGap_PlaygroundIsServedAtRoot(t *testing.T) {
	mux := routes(httpserver.NewReadiness(), http.NotFoundHandler())

	rec := httptest.NewRecorder()
	mux.ServeHTTP(rec, httptest.NewRequest(http.MethodGet, "/", nil))

	if rec.Code != http.StatusOK || !strings.Contains(strings.ToLower(rec.Body.String()), "playground") {
		t.Fatalf("GET / no longer serves the GraphQL playground (status %d): the gap looks closed. "+
			"Remove the row from docs/architecture/known-gaps.md and change this test to assert it stays disabled.", rec.Code)
	}
}

// The authenticated GraphQL endpoint must stay wired at /query.
func TestRoutes_QueryGoesToTheGivenHandler(t *testing.T) {
	called := false
	mux := routes(httpserver.NewReadiness(), http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) { called = true }))

	mux.ServeHTTP(httptest.NewRecorder(), httptest.NewRequest(http.MethodPost, "/query", nil))

	if !called {
		t.Fatal("/query did not reach the GraphQL handler")
	}
}
