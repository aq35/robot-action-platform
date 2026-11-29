// Package adminserver implements the admin.v1.AdminService contract (see
// docs/adr/0029). It aggregates data from internal services for the admin
// UI. Every RPC runs under the caller's own authenticated context, set up
// by pkg/authmw ahead of the handler (see cmd/admin-bff/main.go).
package adminserver

import (
	"context"
	"fmt"

	"connectrpc.com/connect"

	"github.com/kazumahosobe/turbo-octo-funicular/pkg/adminpb"
	"github.com/kazumahosobe/turbo-octo-funicular/pkg/authmw"
	"github.com/kazumahosobe/turbo-octo-funicular/services/admin-bff/internal/reqctx"
	"github.com/kazumahosobe/turbo-octo-funicular/services/admin-bff/internal/userclient"
)

type Server struct {
	UserClient *userclient.Client
}

func New(userClient *userclient.Client) *Server {
	return &Server{UserClient: userClient}
}

func (s *Server) GetMe(
	ctx context.Context,
	req *connect.Request[adminpb.GetMeRequest],
) (*connect.Response[adminpb.GetMeResponse], error) {
	claims, ok := authmw.ClaimsFromContext(ctx)
	if !ok {
		// Defensive only: pkg/authmw.RequireAuth already rejects unauthenticated
		// requests before this handler runs.
		return nil, connect.NewError(connect.CodeUnauthenticated, fmt.Errorf("unauthorized"))
	}
	sub, _ := claims["sub"].(string)
	email, _ := claims["email"].(string)

	resp := &adminpb.GetMeResponse{Sub: sub, Email: email}

	token, ok := reqctx.BearerToken(ctx)
	if !ok {
		return connect.NewResponse(resp), nil
	}

	profile, err := s.UserClient.Me(ctx, token)
	if err != nil {
		// The user profile is supplementary; don't fail the whole call over
		// it, but make the gap visible rather than hiding it silently.
		fmt.Printf("userclient.Me failed: %v\n", err)
		return connect.NewResponse(resp), nil
	}
	if profile != nil {
		resp.UserProfile = &adminpb.UserProfile{
			Id:          profile.ID,
			DisplayName: profile.DisplayName,
			Status:      profile.Status,
		}
	}
	return connect.NewResponse(resp), nil
}
