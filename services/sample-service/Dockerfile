# syntax=docker/dockerfile:1
# Build context must be the repo root (needed to reach ../../pkg): see
# `docker build -f services/sample-service/Dockerfile .`
FROM golang:1.26.11-alpine AS build
WORKDIR /src
COPY pkg/ pkg/
COPY services/sample-service/ services/sample-service/
WORKDIR /src/services/sample-service
RUN go mod download
RUN CGO_ENABLED=0 GOOS=linux go build -o /out/sample-service ./cmd/sample-service

FROM gcr.io/distroless/static-debian12
COPY --from=build /out/sample-service /sample-service
EXPOSE 8080
ENTRYPOINT ["/sample-service"]
