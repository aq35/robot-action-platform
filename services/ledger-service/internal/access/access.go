// Package access loads ledger-service's authorization policy.
package access

import (
	_ "embed"
	"strings"

	stringadapter "github.com/casbin/casbin/v2/persist/string-adapter"

	"github.com/kazumahosobe/turbo-octo-funicular/pkg/authz"
)

// Permissions checked by ledger-service. Code names permissions, never roles (docs/adr/0011).
const (
	ReadAnyProfile = "users:read_any"
)

//go:embed policy.csv
var policy string

// NewEnforcer returns an enforcer for the embedded policy.
func NewEnforcer() (*authz.Enforcer, error) {
	return NewEnforcerWithPolicy(policy)
}

// NewEnforcerWithPolicy returns an enforcer for the given policy text (tests use it to grant permissions).
// An empty policy is valid and grants nothing; Casbin's string adapter rejects
// an empty string, so it is passed as a comment line instead.
func NewEnforcerWithPolicy(text string) (*authz.Enforcer, error) {
	if strings.TrimSpace(text) == "" {
		text = "# empty policy: no permissions granted"
	}
	return authz.New(stringadapter.NewAdapter(text))
}
