---
review_by: "2026-12-31"
---

# ADR 0014: インターネットからは CloudFront の HTTPS だけで入り、ALB は内部専用にする

## ステータス

一部置き換え

`Authorization` ヘッダーをそのまま ALB・サービスへ転送する部分は [ADR 0031](0031-edge-auth-and-internal-service-auth.md) が置き換える(提案中)。CloudFront の HTTPS 限定・ALB 内部専用という決定自体は維持する。

## コンテキスト

各サービスの ALB はインターネットに公開され、80番（HTTP）だけを受けていた。
利用者の Cognito トークンは、暗号化されずに流れていた。
admin-bff は ledger-service を、呼び出し先の公開 ALB の `http://` の URL で呼んでいた。
サービス間の通信も、利用者のトークンを付けたままインターネット経由で行われていた。

このプロジェクトには独自ドメインがない。
そのため、ACM の証明書を ALB に付けて HTTPS にする方法は、今は取れない。

## 決定

- 各サービスの前に CloudFront を置く。利用者は CloudFront の `https://` の URL に接続し、HTTP は HTTPS に転送する。証明書は CloudFront の既定の `*.cloudfront.net` を使う。
- ALB は内部専用にする。CloudFront は VPC オリジンで内部 ALB に接続する。
- ALB の入口は、VPC の CIDR からの通信だけを許す。CloudFront の VPC オリジンも、ほかのサービスも、VPC 内から接続するため。
- サービス間の呼び出しは内部 ALB の URL を使う。`dependsOn` で注入する URL を、公開 URL から内部 URL に替える。
- API の応答は共有キャッシュに残さない。CloudFront のキャッシュ方針は既定の TTL を0にし、`Authorization` をキャッシュキーに含める。キャッシュキーに含めることで、CloudFront がこのヘッダーを ALB に転送する。

## 理由と代替案

- **ALB に ACM の証明書を付ける**: 独自ドメインが必要なので、今は取れない。ドメインを用意したら、CloudFront に独自ドメインと証明書を付ける形で足せる。
- **ECS Service Connect でサービス間をつなぐ**: リクエスト単位の負荷分散と指標が得られる。ただし、今の Blue/Green デプロイ（CodeDeploy）とは組み合わせられない。gRPC の呼び出し元ができ、デプロイ方式を見直すときに再検討する。
- **サービスごとに内部 ALB と公開 ALB を両方持つ**: ALB が倍になり費用が増える。CloudFront の VPC オリジンなら、内部 ALB 1つで両方の役割を担える。

## 受け入れた制約

cdk-nag の次の指摘は、[基準](../../infra/test/nag-baseline.json) に記録して受け入れた。

| 規則 | 内容 | 受け入れる理由 |
| --- | --- | --- |
| CFR1 | 国による接続制限がない | 対象の市場が決まっていない |
| CFR2 | WAF がない | 費用がかかる。一般公開の前に判断する |
| CFR3 | アクセスログがない | 保存先と保存期間の設計が必要。一般公開の前に判断する |
| CFR4 | 古い TLS を許している | 既定の証明書では最低バージョンを指定できない。独自ドメインと証明書が必要 |

## 影響

- [ADR 0007](0007-admin-bff-graphql.md) の「`LEDGER_SERVICE_URL` は公開 ALB を指す」は、この ADR で置き換える。
- VPC の中の通信は HTTP（平文）のままである。VPC 内の通信を暗号化するかは、扱うデータが増えた時点で判断する。[ADR 0022](0022-ledger-caller-identity.md) で台帳接続用のサービス資格情報を導入すると、その資格情報も同じ平文経路を流れる。実データ投入前にこの暗号化要件を再確認する。
- `Authorization` が実際に CloudFront から ALB へ転送されることは、合成とテストでは確かめられない。最初のデプロイで確かめる。
- 守れていることは [ADR 0014 のテスト](../architecture/fitness-functions.md#adr-の決定フィットネス関数) が確かめる。
