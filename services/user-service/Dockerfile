# syntax=docker/dockerfile:1
# Build context must be the repo root (needed to reach ../../pkg): see
# `docker build -f services/user-service/Dockerfile .`
FROM golang:1.26.11-alpine AS build
WORKDIR /src
COPY pkg/ pkg/
COPY services/user-service/ services/user-service/
WORKDIR /src/services/user-service
RUN go mod download
RUN CGO_ENABLED=0 GOOS=linux go build -o /out/user-service ./cmd/user-service

FROM gcr.io/distroless/static-debian12
COPY --from=build /out/user-service /user-service
EXPOSE 8080
ENTRYPOINT ["/user-service"]
