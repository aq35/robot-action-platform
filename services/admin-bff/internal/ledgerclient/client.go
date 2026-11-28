// Package ledgerclient calls ledger-service's public HTTP API on the
// caller's behalf, forwarding the same Cognito bearer token the admin-bff
// itself was called with — there is no separate service-to-service
// credential yet (see docs/adr/0006 for the equivalent gap on the internal
// gRPC side).
package ledgerclient

import (
	"context"
	"encoding/json"
	"fmt"
	"net/http"
	"time"

	"github.com/kazumahosobe/turbo-octo-funicular/pkg/observability"
)

// callTimeout bounds this client's calls to ledger-service; it must be
// comfortably shorter than admin-bff's own request timeout (see
// pkg/httpserver.TimeoutMiddleware in cmd/admin-bff) so a slow ledger-service
// call fails here with a clear error rather than the whole request timing
// out first.
const callTimeout = 5 * time.Second

type Client struct {
	baseURL string
	http    *http.Client
}

func New(baseURL string) *Client {
	return &Client{baseURL: baseURL, http: &http.Client{Timeout: callTimeout}}
}

type User struct {
	ID          string `json:"id"`
	DisplayName string `json:"displayName"`
	Status      string `json:"status"`
}

// Me fetches the caller's own ledger-service user profile using bearerToken.
// A 404 (no profile yet) is not an error: it returns (nil, nil).
func (c *Client) Me(ctx context.Context, bearerToken string) (*User, error) {
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, c.baseURL+"/users/me", nil)
	if err != nil {
		return nil, fmt.Errorf("build request: %w", err)
	}
	req.Header.Set("Authorization", "Bearer "+bearerToken)
	observability.Propagate(req) // same request_id in admin-bff and ledger-service logs

	resp, err := c.http.Do(req)
	if err != nil {
		return nil, fmt.Errorf("call ledger-service: %w", err)
	}
	defer resp.Body.Close()

	if resp.StatusCode == http.StatusNotFound {
		return nil, nil
	}
	if resp.StatusCode != http.StatusOK {
		return nil, fmt.Errorf("ledger-service returned %d", resp.StatusCode)
	}

	var user User
	if err := json.NewDecoder(resp.Body).Decode(&user); err != nil {
		return nil, fmt.Errorf("decode response: %w", err)
	}
	return &user, nil
}
