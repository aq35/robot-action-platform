package authz_test

import (
	"context"
	"fmt"

	stringadapter "github.com/casbin/casbin/v2/persist/string-adapter"

	"github.com/kazumahosobe/turbo-octo-funicular/pkg/authz"
)

// The sample policy from ADR 0011. `p` lines grant a permission to a role,
// `g` lines give a user a role. Code only ever asks about the permission.
// This example is shown in the package docs and run by `go test`, so the ADR's
// sample cannot silently stop working.
func ExampleEnforcer_Can() {
	policy := `
p, role:jp_finance_manager, ledger:approve_adjustment
g, user-123, role:jp_finance_manager
`
	enforcer, err := authz.New(stringadapter.NewAdapter(policy))
	if err != nil {
		panic(err)
	}
	ctx := context.Background()

	canApprove, _ := enforcer.Can(ctx, "user-123", "ledger:approve_adjustment", "")
	canRead, _ := enforcer.Can(ctx, "user-123", "ledger:read", "")
	fmt.Println("user-123 ledger:approve_adjustment:", canApprove)
	fmt.Println("user-123 ledger:read:", canRead)
	// Output:
	// user-123 ledger:approve_adjustment: true
	// user-123 ledger:read: false
}
