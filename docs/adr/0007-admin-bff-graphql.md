# ADR 0007: `admin-bff`はGraphQL(gqlgen)で、トークンは素通しで集約する

## ステータス

置き換え済み

プロフィールの代理認証は [ADR 0019](0019-user-profile-service-boundary.md) に従う。台帳 gRPC へのサービス認証は [ADR 0022](0022-ledger-caller-identity.md) を適用する。
GraphQL(gqlgen)採用の判断自体は [ADR 0029](0029-admin-bff-connect-rpc.md) が置き換えた。

## コンテキスト

管理画面用フロントエンドをVueとReactで両方試作し、保守性やAIとの相性を比較したいという話があった。その際のAPI契約をOpenAPI(REST)にするかGraphQLにするか検討し、**GraphQLを選択**した。フロントエンド側(Vue/React)の試作自体は今回のスコープ外とし、BFF(GraphQL側)の土台のみを作る。

## 決定事項

- **`admin-bff`を既存構成に準じた新サービスとして追加**する([ADR 0003](0003-per-service-pipeline.md)のサービス単位パイプラインに従う: 自分のECR/OIDCロール/パイプラインを持つ)。
- **GraphQLサーバーは`gqlgen`**(`github.com/99designs/gqlgen`)。Goでのスキーマファースト・型安全なコード生成の標準的選択で、フロントエンド側の`graphql-code-generator`とも相性がよい。
- **認証はCognito JWTをそのまま素通し(フォワード)する**: `admin-bff`はCognitoトークンを自分でも検証する(`pkg/authmw`を再利用、3箇所目の利用)が、`ledger-service`を呼ぶ際は同じBearerトークンをそのまま転送する。これにより、新しいサービス間認証の仕組み(IAM/mTLS/サービスアカウント)を今回は作らずに済む。
- **集約の例として`Query.me`を実装**: Cognitoトークンのclaims(sub/email)と、`ledger-service`の`GET /users/me`(同じトークンで呼ぶ)の結果を1つのGraphQLレスポンスにまとめる。BFFが複数サービスを束ねる、という最小限の実例。(当時の構成。[ADR 0019](0019-user-profile-service-boundary.md)で呼び先は`user-service`の`/users/me`に変わった。GraphQLの型名`LedgerUser`は未改名のまま残っている — [既知のギャップ](../architecture/known-gaps.md)参照)
- **`ledger-service`の内部gRPC(ADR 0006)は使わない**: `admin-bff`が今呼ぶのはユーザープロフィール(`/users/me`、公開HTTP API)であり、台帳のコア操作(仕訳・残高)ではないため。

## 影響・既知の制約

- **トークン素通しの限界**: `admin-bff`が「ユーザーの代わりに」ではなく「バックグラウンドで単独で」呼び先サービスを呼びたくなったとき(定期バッチ・管理者操作など)、転送できるユーザートークンが存在しない。その時点でサービス間認証(IAMやサービスアカウント用のクライアントクレデンシャル等)を別途設計する。
- **GraphQL Playgroundは`/`で有効なまま**: 開発時の利便性のためそのままにしている。本番運用する場合は無効化を検討する。
- `admin-bff`の`LEDGER_SERVICE_URL`は`ledger-service`の(公開)ALB DNS名を指す仕組みだった(当時の構成)。現行は2点とも変わっている: ①呼び先は[ADR 0019](0019-user-profile-service-boundary.md)で`user-service`になり環境変数も`USER_SERVICE_URL`に変わった、②ALB自体が[ADR 0014](0014-cloudfront-https-and-internal-alb.md)で内部専用になり、外部公開はCloudFrontのHTTPSのみを経由する。「依存先のURLを自動注入する」という`infra`側の仕組み自体は変わっていない。
- Vue/Reactのフロントエンド比較、`graphql-code-generator`によるクライアント側の型生成は未着手(今回のスコープ外)。
