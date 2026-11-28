package handler_test

// Known gaps as executable tests (docs/architecture/known-gaps.md).
// Each test asserts the gap STILL EXISTS. When someone closes the gap, the
// test fails on purpose: then delete the row in known-gaps.md and turn the
// test around so it guards the fix instead.

import (
	"net/http"
	"net/http/httptest"
	"testing"

	"github.com/kazumahosobe/turbo-octo-funicular/services/ledger-service/internal/handler"
	"github.com/kazumahosobe/turbo-octo-funicular/services/ledger-service/internal/testdb"
)

// known-gaps.md「プロフィール参照の認可が未実装」:
// GET /users/{id} returns any user's profile, without checking who is asking.
func TestKnownGap_AnyUsersProfileIsReadable(t *testing.T) {
	pool := testdb.Open(t)
	someoneElse := testdb.CreateUser(t, pool, "someone-else")

	req := httptest.NewRequest(http.MethodGet, "/users/"+someoneElse, nil)
	req.SetPathValue("id", someoneElse)
	rec := httptest.NewRecorder()
	handler.NewUserStore(pool).GetByID(rec, req)

	if rec.Code != http.StatusOK {
		t.Fatalf("GET /users/{id} for another user returned %d, not 200: the gap looks closed. "+
			"Remove the row from docs/architecture/known-gaps.md and change this test to assert the profile is refused.", rec.Code)
	}
}
