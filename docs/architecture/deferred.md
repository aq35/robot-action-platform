# 今はやらないこと

【現行】レビューで挙がった改善案のうち、検討したうえで今は実装しないものを、見直すきっかけとともに記録する。
同じ提案をもう一度受けたら、まずここを見る。
きっかけが来たら、ADR を書いて実装し、この表から行を消す。
今の穴（実装すべきなのに未実装のもの）は [既知のギャップ](known-gaps.md) に書く。ここに書くのは、意図して先送りしたものだけである。

## 境界と認証

| 項目 | 今の割り切り | 見直すきっかけ | 根拠 |
| --- | --- | --- | --- |
| 一般ユーザー向けの BFF | user-service がプロフィールの公開 HTTP API を持つ。BFF を作っても、今は中継するだけになる | 業務サービスができ、利用者向けに複数のサービスを束ねる必要が出たとき | [ADR 0006](../adr/0006-ledger-core-internal-only-boundary.md) |
| JWT の失効をリクエストごとに確かめる | Admin の操作がまだない。毎回 DB を引くと JWT の利点を失う | Admin に書き込み操作を足すとき。トークンの有効期限を短くし、影響の大きい操作だけ失効を確かめる | [Admin コンソールの設計案](../design/admin-console.md) |
| SMS の多要素認証 | MFA も SMS も使っていないので、SMS を悪用した高額請求の対象にならない | MFA を有効にするとき。SMS は使わず、認証アプリかパスキーにする | [auth-stack.ts](../../infra/lib/auth-stack.ts) |
| ECS Service Connect | 今の Blue/Green デプロイ（CodeDeploy）と組み合わせられない | gRPC の呼び出し元ができ、デプロイ方式を見直すとき。認証方式の比較候補の1つとして [ADR 0022](../adr/0022-ledger-caller-identity.md) の要件とあわせて検討する | [ADR 0014](../adr/0014-cloudfront-https-and-internal-alb.md) |

## 通信と gRPC

| 項目 | 今の割り切り | 見直すきっかけ | 根拠 |
| --- | --- | --- | --- |
| proto の破壊的変更の検出（buf breaking） | gRPC の呼び出し元がまだなく、互換性を壊しても影響を受ける側がない | 最初の gRPC クライアントを作るとき | [台帳の gRPC API](ledger-api.md) |
| gRPC の期限の受け渡し、エラーの変換、keepalive、メタデータの大きさ | 同上。設定値は、実際の接続経路と待ち時間を測ってから決める | 同上 | [gRPC の切り分け](../guides/grpc-troubleshooting.md) |
| GraphQL の DataLoader とクエリの複雑度の上限 | 今のスキーマには一覧がなく、上限に届くクエリを作れない | 一覧を返すクエリを足すとき | [ADR 0007](../adr/0007-admin-bff-graphql.md) |
| GraphQL から Connect-RPC / gRPC-Gateway への切替 | `admin-bff` のクエリはまだ1つだけで、GraphQL(gqlgen)のまま進める | 利用するクライアントがWeb1つだけで確定し、複数クライアント向けの柔軟なフィールド取得が不要と分かったとき | [ADR 0007](../adr/0007-admin-bff-graphql.md) |

## 台帳とデータ

| 項目 | 今の割り切り | 見直すきっかけ | 根拠 |
| --- | --- | --- | --- |
| 読み取りと書き込みの接続先の分離 | reader のインスタンスがなく、分けても同じ接続先になる | reader か、別リージョンの複製を足すとき | [信頼性チェックリスト](reliability-checklist.md) |
| 接続プールの設定を環境変数にする、RDS Proxy | タスクは1つで、接続数は上限内に収まる | タスクを増やすとき | [ADR 0005](../adr/0005-db-client-and-connection-pooling.md) |
| 税・為替・チャージバックを記録する口座モデル | 月額課金の口座モデル自体が未決 | 月額課金の口座モデルを決めるとき | [月額課金の設計案](../design/ledger-monthly-billing.md) |
| 通貨コードと通貨の小数桁の検証 | 台帳は最小単位の整数と通貨コードを受け取るだけで、通貨コードを検証しない | 2つ目の通貨を扱うとき | [ADR 0008](../adr/0008-global-expansion-readiness.md) |
| BCP 47 のロケール（`zh-Hans`、`pt-BR` など） | 言語設定を持つ列がまだない | 多言語の画面や通知を作るとき | [ADR 0009](../adr/0009-scheduling-and-i18n-readiness.md) |

## 運用と CI/CD

| 項目 | 今の割り切り | 見直すきっかけ | 根拠 |
| --- | --- | --- | --- |
| 手動承認をやめる | 環境が1つで本番を兼ねるので、承認を残す | 検証環境を分けるとき。検証は自動、本番だけ承認にする | [ADR 0002](../adr/0002-cicd-hybrid-pipeline.md) |
| GitHub Actions から直接デプロイする | CI と本番の権限を分けるため、CodePipeline を残す | GitHub の上だけでデプロイの結果まで見たい、という要望が出たとき | [ADR 0002](../adr/0002-cicd-hybrid-pipeline.md) |
| AppConfig の Agent（サイドカー） | フラグがまだない | 最初のフラグを足すとき。まずアプリ内のキャッシュで読む | [ADR 0004](../adr/0004-ledger-service-database.md) |
| 障害を注入するテスト | 同時送信のテストはある。DB のロックエラーや gRPC のタイムアウトは注入していない | 業務サービスから記帳を始めるとき | [文書を確かめるテスト](fitness-functions.md) |

## 開発環境

| 項目 | 今の割り切り | 見直すきっかけ | 根拠 |
| --- | --- | --- | --- |
| Makefile や Taskfile | 手順は [AGENTS.md](../../AGENTS.md#終える前に実行する) と README の表にまとめ、CI には直接書く。間に層を増やさない | 手順が増えて、表で追えなくなったとき | — |
| Docker Compose とポートの割り当て表 | gRPC のサービスは1つで、ポートは衝突しない | gRPC のサービスが2つ以上になり、手元で同時に動かすとき | — |

## 【未決】ユーザーが決めること

- LICENSE: どのライセンスにするか（リポジトリは公開されている）。

Dependabot は [dependabot.yml](../../.github/dependabot.yml)、脆弱性の報告の窓口は [SECURITY.md](../../SECURITY.md) で決めた。
