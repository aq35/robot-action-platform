// Package reqctx carries the caller's raw bearer token through context,
// separately from pkg/authmw's verified claims, so resolvers can forward it
// to other internal services without re-deriving it.
package reqctx

import "context"

type ctxKey string

const bearerTokenKey ctxKey = "bearerToken"

func WithBearerToken(ctx context.Context, token string) context.Context {
	return context.WithValue(ctx, bearerTokenKey, token)
}

func BearerToken(ctx context.Context) (string, bool) {
	token, ok := ctx.Value(bearerTokenKey).(string)
	return token, ok && token != ""
}
