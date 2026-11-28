// Package authz is a template for permission-based authorization (see
// docs/adr/0011): application code never checks a role name, only a
// permission string (e.g. "ledger:approve_adjustment"). Which roles grant
// which permissions, and which users hold which roles, lives in policy data
// outside the code — here, Casbin's RBAC engine loaded from a
// github.com/casbin/casbin/v2/persist.Adapter (file/string for now; swap in
// a DB- or AppConfig-backed adapter later without changing callers).
//
// Nothing in this repo uses this package yet: every service currently has a
// single, undifferentiated permission level ("any authenticated user"), so
// there is nothing to gate. See authz_test.go for example usage.
package authz

import (
	"context"
	"embed"
	"fmt"

	"github.com/casbin/casbin/v2"
	"github.com/casbin/casbin/v2/model"
	"github.com/casbin/casbin/v2/persist"
)

//go:embed model.conf
var modelFS embed.FS

type Enforcer struct {
	e *casbin.Enforcer
}

// New builds an Enforcer whose policy (role -> permission, user -> role
// assignments) comes from adapter. Use persist/file-adapter for a policy.csv
// on disk, persist/string-adapter for an in-memory/test policy, or a custom
// adapter backed by a database or AppConfig in production.
func New(adapter persist.Adapter) (*Enforcer, error) {
	modelConf, err := modelFS.ReadFile("model.conf")
	if err != nil {
		return nil, fmt.Errorf("read embedded model.conf: %w", err)
	}
	m, err := model.NewModelFromString(string(modelConf))
	if err != nil {
		return nil, fmt.Errorf("parse model.conf: %w", err)
	}

	e, err := casbin.NewEnforcer(m, adapter)
	if err != nil {
		return nil, fmt.Errorf("init casbin enforcer: %w", err)
	}
	return &Enforcer{e: e}, nil
}

// Can reports whether userID may perform permission (e.g.
// "ledger:approve_adjustment"). resource is reserved for future ABAC-style
// context (e.g. a target's country_code, see docs/adr/0008) and is
// currently unused by the matcher in model.conf.
func (en *Enforcer) Can(ctx context.Context, userID, permission, resource string) (bool, error) {
	allowed, err := en.e.Enforce(userID, permission)
	if err != nil {
		return false, fmt.Errorf("evaluate policy: %w", err)
	}
	return allowed, nil
}
