package httpserver

import (
	"context"
	"errors"
	"log"
	"net/http"
	"os"
	"os/signal"
	"syscall"
	"time"
)

// Run starts srv and blocks until SIGTERM/SIGINT, then drains it:
//  1. flips readiness to false (the ALB stops sending new traffic once its
//     health check notices, within gracePeriod);
//  2. calls srv.Shutdown, which stops accepting new connections and waits
//     up to shutdownTimeout for in-flight requests to finish;
//  3. runs cleanup (e.g. closing a DB pool) after Shutdown returns.
//
// gracePeriod + shutdownTimeout must stay under the ECS task's stopTimeout
// (set in FargateServiceStack) or ECS kills the process before this finishes.
func Run(srv *http.Server, readiness *Readiness, gracePeriod, shutdownTimeout time.Duration, cleanup func()) error {
	errCh := make(chan error, 1)
	go func() {
		if err := srv.ListenAndServe(); err != nil && !errors.Is(err, http.ErrServerClosed) {
			errCh <- err
		}
	}()

	sigCh := make(chan os.Signal, 1)
	signal.Notify(sigCh, syscall.SIGTERM, syscall.SIGINT)

	select {
	case err := <-errCh:
		return err
	case sig := <-sigCh:
		log.Printf("received %s, draining", sig)
	}

	readiness.Set(false)
	time.Sleep(gracePeriod)

	ctx, cancel := context.WithTimeout(context.Background(), shutdownTimeout)
	defer cancel()
	err := srv.Shutdown(ctx)

	if cleanup != nil {
		cleanup()
	}
	return err
}
