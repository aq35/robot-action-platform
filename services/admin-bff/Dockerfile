# syntax=docker/dockerfile:1
# Build context must be the repo root (needed to reach ../../pkg): see
# `docker build -f services/admin-bff/Dockerfile .`
FROM golang:1.26.11-alpine AS build
WORKDIR /src
COPY pkg/ pkg/
COPY services/admin-bff/ services/admin-bff/
WORKDIR /src/services/admin-bff
RUN go mod download
RUN CGO_ENABLED=0 GOOS=linux go build -o /out/admin-bff ./cmd/admin-bff

FROM gcr.io/distroless/static-debian12
COPY --from=build /out/admin-bff /admin-bff
EXPOSE 8080
ENTRYPOINT ["/admin-bff"]
