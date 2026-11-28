package handler_test

// GET /users/{id} authorization (docs/adr/0015). These tests replaced
// TestKnownGap_AnyUsersProfileIsReadable once the gap was closed: they now
// guard the fix instead of recording the gap.

import (
	"context"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	"github.com/golang-jwt/jwt/v5"

	"github.com/kazumahosobe/turbo-octo-funicular/pkg/authmw"
	"github.com/kazumahosobe/turbo-octo-funicular/pkg/authz"
	"github.com/kazumahosobe/turbo-octo-funicular/services/ledger-service/internal/access"
	"github.com/kazumahosobe/turbo-octo-funicular/services/ledger-service/internal/handler"
	"github.com/kazumahosobe/turbo-octo-funicular/services/ledger-service/internal/testdb"
)

func enforcer(t *testing.T, policy string) *authz.Enforcer {
	t.Helper()
	en, err := access.NewEnforcerWithPolicy(policy)
	if err != nil {
		t.Fatal(err)
	}
	return en
}

// getByID calls GET /users/{id} as the signed-in user with Cognito sub callerSub.
func getByID(t *testing.T, store *handler.UserStore, callerSub, id string) *httptest.ResponseRecorder {
	t.Helper()
	req := httptest.NewRequest(http.MethodGet, "/users/"+id, nil)
	req.SetPathValue("id", id)
	req = req.WithContext(authmw.WithClaims(context.Background(), jwt.MapClaims{"sub": callerSub}))
	rec := httptest.NewRecorder()
	store.GetByID(rec, req)
	return rec
}

func TestGetByID_OwnProfileIsReturned(t *testing.T) {
	pool := testdb.Open(t)
	me := testdb.CreateUser(t, pool, "me")
	store := handler.NewUserStore(pool, enforcer(t, ""))

	if rec := getByID(t, store, "me", me); rec.Code != http.StatusOK {
		t.Fatalf("own profile: status %d, want 200", rec.Code)
	}
}

func TestGetByID_AnotherUsersProfileIsRefusedLikeAMissingOne(t *testing.T) {
	pool := testdb.Open(t)
	testdb.CreateUser(t, pool, "me")
	someoneElse := testdb.CreateUser(t, pool, "someone-else")
	store := handler.NewUserStore(pool, enforcer(t, "")) // no one holds users:read_any

	rec := getByID(t, store, "me", someoneElse)
	if rec.Code != http.StatusNotFound {
		t.Fatalf("another user's profile: status %d, want 404", rec.Code)
	}
	if strings.Contains(rec.Body.String(), "someone-else@example.com") {
		t.Fatal("refused response leaked the other user's email")
	}
	missing := getByID(t, store, "me", "00000000-0000-0000-0000-000000000000")
	if missing.Code != rec.Code || missing.Body.String() != rec.Body.String() {
		t.Fatalf("refused (%d %q) and missing (%d %q) responses differ, which reveals that the id exists",
			rec.Code, rec.Body.String(), missing.Code, missing.Body.String())
	}
}

func TestGetByID_ReadAnyPermissionAllowsOtherProfiles(t *testing.T) {
	pool := testdb.Open(t)
	someoneElse := testdb.CreateUser(t, pool, "someone-else")
	policy := "p, role:support, " + access.ReadAnyProfile + "\ng, operator, role:support\n"
	store := handler.NewUserStore(pool, enforcer(t, policy))

	if rec := getByID(t, store, "operator", someoneElse); rec.Code != http.StatusOK {
		t.Fatalf("holder of %s: status %d, want 200", access.ReadAnyProfile, rec.Code)
	}
}

func TestEmbeddedPolicy_GrantsReadAnyToNoOne(t *testing.T) {
	en, err := access.NewEnforcer()
	if err != nil {
		t.Fatal(err)
	}
	if ok, _ := en.Can(context.Background(), "any-user", access.ReadAnyProfile, ""); ok {
		t.Fatal("the shipped policy grants users:read_any; update docs/adr/0015 and this test if that is intended")
	}
}
