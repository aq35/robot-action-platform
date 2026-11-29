module github.com/kazumahosobe/turbo-octo-funicular/services/admin-bff

go 1.26.11

require (
	connectrpc.com/connect v1.19.0
	github.com/kazumahosobe/turbo-octo-funicular/pkg v0.0.0-00010101000000-000000000000
	go.uber.org/automaxprocs v1.6.0
)

require (
	github.com/MicahParks/jwkset v0.11.4 // indirect
	github.com/MicahParks/keyfunc/v3 v3.9.2 // indirect
	github.com/golang-jwt/jwt/v5 v5.3.1 // indirect
	golang.org/x/net v0.61.0 // indirect
	golang.org/x/sys v0.49.0 // indirect
	golang.org/x/text v0.43.0 // indirect
	golang.org/x/time v0.15.0 // indirect
	google.golang.org/genproto/googleapis/rpc v0.0.0-20260817212433-ac3dfec99bb1 // indirect
	google.golang.org/grpc v1.85.0 // indirect
	google.golang.org/protobuf v1.36.12 // indirect
)

replace github.com/kazumahosobe/turbo-octo-funicular/pkg => ../../pkg
