package graph

// This file will not be regenerated automatically.
//
// It serves as dependency injection for your app, add any dependencies you require
// here.

import "github.com/kazumahosobe/turbo-octo-funicular/services/admin-bff/internal/ledgerclient"

type Resolver struct {
	LedgerClient *ledgerclient.Client
}
