---
covers:
  - infra/test/**
  - pkg/authz/*_test.go
  - pkg/observability/*_test.go
  - pkg/httpserver/*_test.go
  - services/ledger-service/internal/**/*_test.go
  - services/user-service/internal/**/*_test.go
  - services/admin-bff/cmd/admin-bff/*_test.go
---

# 文書を確かめるテスト

【現行】文書に書いた決定・要件・ギャップのうち、機械で確かめられるものはテストにしている。
テストが通っている限り、下の表に挙げた主張は正しい。食い違えば CI が落ちる。
表にない主張は、テストでは確かめていない。人が読んで確かめる。
仕組みそれぞれの考え方は [文書を確かめる仕組み](../glossary/docs-as-tests.md)、使い分けは [ドキュメントの書き方](../guides/writing-docs.md#文書をテストで確かめる) を参照する。

## ADR の決定（フィットネス関数）

| 決定 | テスト | 確かめていること |
| --- | --- | --- |
| [ADR 0006](../adr/0006-ledger-core-internal-only-boundary.md) 台帳のコア操作は内部専用 | [architecture.test.ts](../../infra/test/architecture.test.ts) | インターネットから gRPC ポートへ届く入口、ALB のリスナー、公開ポートがないこと。ポート番号は ledger-service の main.go から読む |
| [ADR 0003](../adr/0003-per-service-pipeline.md) 権限はサービスごと | [architecture.test.ts](../../infra/test/architecture.test.ts) | OIDC ロールが自分の GitHub Environment だけを信頼し、自分の ECR だけに push できること。信頼するリポジトリ名が、実際の GitHub のリポジトリと一致すること |
| [ADR 0011](../adr/0011-authorization-permission-based.md) ロール名で判定しない | [adr0011_test.go](../../pkg/authz/adr0011_test.go) | Go のコードに、ロール名を比べる代表的な書き方（`role == "..."`、`HasRole(` など）がないこと。それ以外の書き方は検出できない |
| [ADR 0011](../adr/0011-authorization-permission-based.md) のサンプルポリシー | [example_test.go](../../pkg/authz/example_test.go) | ADR の例が今の `authz` で動くこと（godoc にも表示される） |
| [ADR 0014](../adr/0014-cloudfront-https-and-internal-alb.md) 外からは CloudFront の HTTPS だけ | [architecture.test.ts](../../infra/test/architecture.test.ts) | 公開 ALB とインターネットからの入口がないこと。CloudFront が HTTPS に転送し、API をキャッシュしないこと。サービス間は内部 ALB を使うこと |
| [ADR 0015](../adr/0015-profile-read-authorization.md) 他人のプロフィールは権限が要る | [users_authz_test.go](../../services/user-service/internal/handler/users_authz_test.go) | 他人のプロフィールは存在しないものと同じ 404 になり、権限があれば読めること。同梱のポリシーが誰にも権限を与えていないこと |
| [ADR 0016](../adr/0016-request-id-and-structured-logs.md) リクエスト ID でつなぐ | [observability_test.go](../../pkg/observability/observability_test.go) | ID がログ・応答・HTTP と gRPC の呼び出しに受け渡されること。不正な ID は置き換えられること |
| [ADR 0017](../adr/0017-ledger-database-deletion-protection.md) 台帳 DB を削除から守る | [architecture.test.ts](../../infra/test/architecture.test.ts) | 既定で削除保護が有効で、スタックを消してもスナップショットが残ること。明示したときだけ削除できること |
| テスト用の Postgres と本番の版を揃える | [architecture.test.ts](../../infra/test/architecture.test.ts) | CI・README・テスト用の部品にある Postgres のイメージの版が、Aurora のエンジンの版と同じであること |
| ログを無期限に残さない | [architecture.test.ts](../../infra/test/architecture.test.ts) | すべてのロググループに保持期間があり、CodeBuild が既定のロググループを使わないこと |
| [ADR 0027](../adr/0027-compatible-database-releases.md) 移行とデプロイで同じイメージを使う | [architecture.test.ts](../../infra/test/architecture.test.ts) | 両ステージが同じビルド成果物を受け取り、移行タスク定義をダイジェストで固定する設定であること |
| gRPC が止まったタスクに流さない | [readiness_test.go](../../pkg/httpserver/readiness_test.go) | readiness のチェックが1つでも失敗したら 503 を返すこと。ledger-service は gRPC の稼働をこのチェックに入れている |
| [ADR 0029](../adr/0029-admin-bff-connect-rpc.md) admin-bffはConnect-RPCに統一 | [routes_test.go](../../services/admin-bff/cmd/admin-bff/routes_test.go) | `/` に何も配信しないこと。認証済みの admin.v1.AdminService ハンドラが決めたパスに配線されていること |
| AWS のセキュリティ規則 | [nag.test.ts](../../infra/test/nag.test.ts) | cdk-nag の違反が [基準](../../infra/test/nag-baseline.json) から増えないこと。減ったら基準も減らす |

## 要件の受け入れ条件

| 要件 | テスト |
| --- | --- |
| [共通 PRD](../prd/global-service-platform.md#初期検証の成功指標)「同一の通知を100回再送しても確定記帳は1件」 | [acceptance_test.go](../../services/ledger-service/internal/ledgercore/acceptance_test.go) `TestAcceptance_SameNotificationResent100Times_PostsOnce` |
| [台帳 PRD](../prd/ledger.md#要件と受け入れ条件)「同時に再送しても一件分だけ反映」 | 同上 `TestAcceptance_ConcurrentResends_PostOnce` |
| 台帳 PRD「同じキーで内容が違う依頼は拒否」 | 同上 `TestAcceptance_SameKeyDifferentPayload_IsRejected` |
| 台帳 PRD「途中で失敗しても片側だけは残らない」 | 同上 `TestAcceptance_FailedPosting_LeavesNoPartialRecord` |

## 既知のギャップ

ギャップのテストは「ギャップがまだある」ことを確かめる。
ギャップを解消するとテストが落ちるので、[既知のギャップ](known-gaps.md) の行を消し、テストを「守られている」ことを確かめる形に反転する。

| ギャップ | テスト |
| --- | --- |
| （現在、既知のギャップに対応するテストはない） | — |

## コードから生成する文書

| 文書 | 元 | 最新かの確認 |
| --- | --- | --- |
| [台帳の gRPC API](ledger-api.md) | [ledger.proto](../../proto/ledger/v1/ledger.proto) | CI で `gen_proto_docs.py --check` |
| [admin の gRPC API](admin-api.md) | [admin.proto](../../proto/admin/v1/admin.proto) | CI で `gen_proto_docs.py --check` |
