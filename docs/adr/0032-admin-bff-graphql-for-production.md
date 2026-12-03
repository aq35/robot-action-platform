---
review_by: "2027-01-15"
---

# ADR 0032: admin-bffの契約をGraphQLに戻す(実務基準での再採用)

## ステータス

提案

## コンテキスト

[ADR 0007](0007-admin-bff-graphql.md)はadmin-bffの契約にGraphQL(gqlgen)を採用したが、[ADR 0029](0029-admin-bff-connect-rpc.md)がこれを置き換え、Connect-RPC(`.proto`)に統一した。ADR 0029は「クライアントが増え、クライアントごとに異なるフィールド取得が必要になったとき」をGraphQL再導入の条件として記録していた。

[ADR 0030](0030-shift-to-production-basis.md)の実務基準では、フロントエンド(管理画面・今後増える画面)からの柔軟なデータ取得と開発効率を重視し、GraphQLを採用する前提で設計を進めたい。

## 正直に書く: ADR 0029の再考条件は、まだ事実として満たされていない

ADR 0029が置いた条件(複数の具体的なクライアントが、それぞれ異なるフィールド取得を必要としている)は、本ADR作成時点では**事実として確認できていない**。admin-bffのクライアントは現時点で管理コンソール1つであり、RPCも`GetMe`のみ。

本ADRは、この条件が事実として満たされたことを理由にGraphQLへ戻すのではない。[ADR 0030](0030-shift-to-production-basis.md)で前提を実務基準に切り替えたことに伴い、**今後クライアント(管理画面に加えて他の画面・チーム)が増えることを見込んだ、前向きな判断**として採用する。実際に複数クライアントが存在し、かつフィールド取得の要求が分かれる状況になったことを確認してから決めるのではなく、その状況を見込んで先に投資する、という判断の性質の違いを記録しておく。

## 決定

- admin-bffの契約をGraphQL(`gqlgen`)に戻す。[ADR 0029](0029-admin-bff-connect-rpc.md)が置き換え済みにしていたgqlgen関連の判断を、本ADRが改めて置き換える。
- 既存のConnect-RPC(`.proto`)で定義していた`AdminService.GetMe`相当は、GraphQLの`Query.me`として再実装する。
- N+1問題への対策([ADR 0029](0029-admin-bff-connect-rpc.md)が自動生成変換基盤を採用しない理由の一つにしていた)は、`dataloader`パターンを最初から導入することで対応する。

## 理由と代替案

- **Connect-RPCを維持する案**: 単一クライアント・単一RPCの現状では、Connect-RPCの型安全性とシンプルさに利点がある。ただし実務基準では、今後クライアントが増える見込みに対して、その都度`.proto`を増やすより、GraphQLのクライアント主導のフィールド選択の方が開発効率に資すると判断した。
- **GraphQLスキーマを`.proto`から自動生成する案**([ADR 0029](0029-admin-bff-connect-rpc.md)が検討し棄却した案): 今回も採用しない。変換基盤自体の保守コストは、クライアントが増えても解消しないため。
- **`autobind`での型マッピングを使う案**: 今回は`.proto`を廃止するため、この案は前提が成立しない。

## 影響

- [services/admin-bff](../../services/admin-bff)の`graph/`・`gqlgen.yml`を復元(または再作成)し、`.proto`関連のファイルを削除する。移行作業は本ADR承認後に小さなPRで進める。
- [docs/architecture/admin-api.md](../architecture/admin-api.md)(`.proto`から自動生成)は廃止し、GraphQLスキーマから生成する形式に置き換える。
- [ADR 一覧](README.md)のADR 0029の行を「置き換え済み」に更新し、置き換え先を本ADRにする。
- 本ADRの採用理由が「事実の確認」ではなく「前向きな見込み」であることから、**実際に複数クライアント・フィールド差異が発生しなかった場合、この投資が回収できない可能性がある**。半年〜1年程度でクライアントの実態を見直すことを[docs/architecture/known-gaps.md](../architecture/known-gaps.md)に記録する。
