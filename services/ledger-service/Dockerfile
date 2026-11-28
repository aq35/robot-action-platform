# syntax=docker/dockerfile:1
# Build context must be the repo root (needed to reach ../../pkg): see
# `docker build -f services/ledger-service/Dockerfile .`
FROM golang:1.26.11-alpine AS build
WORKDIR /src
COPY pkg/ pkg/
COPY services/ledger-service/ services/ledger-service/
WORKDIR /src/services/ledger-service
RUN go mod download
RUN CGO_ENABLED=0 GOOS=linux go build -o /out/ledger-service ./cmd/ledger-service

FROM gcr.io/distroless/static-debian12
COPY --from=build /out/ledger-service /ledger-service
EXPOSE 8080
# Internal-only gRPC (ledger.v1.LedgerService, see docs/adr/0006) — not
# wired into any ALB/listener yet, so this is unreachable from outside the
# task until the infra layer explicitly exposes it internally.
EXPOSE 9090
ENTRYPOINT ["/ledger-service"]
