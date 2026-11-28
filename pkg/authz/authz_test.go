package authz

import (
	"context"
	"testing"

	stringadapter "github.com/casbin/casbin/v2/persist/string-adapter"
)

// Example policy matching docs/adr/0011's sample: a role grants a
// permission (`p`), and a user is assigned a role (`g`).
const examplePolicy = `
p, role:jp_finance_manager, ledger:approve_adjustment
p, role:us_cs_lead, ledger:read
g, user-123, role:jp_finance_manager
g, user-456, role:us_cs_lead
`

func newTestEnforcer(t *testing.T) *Enforcer {
	t.Helper()
	en, err := New(stringadapter.NewAdapter(examplePolicy))
	if err != nil {
		t.Fatalf("New() failed: %v", err)
	}
	return en
}

func TestCan_GrantedThroughRole(t *testing.T) {
	en := newTestEnforcer(t)

	allowed, err := en.Can(context.Background(), "user-123", "ledger:approve_adjustment", "")
	if err != nil {
		t.Fatalf("Can() returned error: %v", err)
	}
	if !allowed {
		t.Error("user-123 (role:jp_finance_manager) should be allowed ledger:approve_adjustment")
	}
}

func TestCan_DeniedWithoutRole(t *testing.T) {
	en := newTestEnforcer(t)

	allowed, err := en.Can(context.Background(), "user-456", "ledger:approve_adjustment", "")
	if err != nil {
		t.Fatalf("Can() returned error: %v", err)
	}
	if allowed {
		t.Error("user-456 (role:us_cs_lead) should not be allowed ledger:approve_adjustment")
	}
}

func TestCan_UnknownUserDenied(t *testing.T) {
	en := newTestEnforcer(t)

	allowed, err := en.Can(context.Background(), "nobody", "ledger:read", "")
	if err != nil {
		t.Fatalf("Can() returned error: %v", err)
	}
	if allowed {
		t.Error("a user with no role assignment should not be allowed anything")
	}
}
