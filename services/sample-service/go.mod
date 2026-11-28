module github.com/kazumahosobe/turbo-octo-funicular/services/sample-service

go 1.26.0

require (
	github.com/kazumahosobe/turbo-octo-funicular/pkg v0.0.0
	go.uber.org/automaxprocs v1.6.0
)

require (
	github.com/MicahParks/jwkset v0.11.4 // indirect
	github.com/MicahParks/keyfunc/v3 v3.9.2 // indirect
	github.com/golang-jwt/jwt/v5 v5.3.1 // indirect
	golang.org/x/time v0.15.0 // indirect
)

replace github.com/kazumahosobe/turbo-octo-funicular/pkg => ../../pkg
