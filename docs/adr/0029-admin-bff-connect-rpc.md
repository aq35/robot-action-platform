---
review_by: "2027-02-28"
---

# ADR 0029: admin-bff の契約を GraphQL から Connect-RPC(.proto)に統一する

## ステータス

置き換え済み

[ADR 0032](0032-admin-bff-graphql-for-production.md)(提案中)が、GraphQL再採用の判断としてこのADRを置き換える。

## 背景

admin-bff は [ADR 0007](0007-admin-bff-graphql.md) で GraphQL(gqlgen)を採用した。
採用時の前提は Vue/React 両方のフロントエンド試作だったが、その試作自体は着手していない。
現時点で `/query` を呼ぶクライアントはなく、GraphQL スキーマと `.proto` の二重管理は実在しない。
レビューでは、二重管理が実際に発生する前に `.proto`(Connect-RPC)へ一本化する案が繰り返し出た。

## 決定

admin-bff の API 契約を `.proto`(Connect-RPC)に一本化し、GraphQL(gqlgen)をやめる。
本 ADR は ADR 0007 の GraphQL 採用の判断を置き換える。
`pkg/authmw` と `pkg/observability` の HTTP ミドルウェアは、GraphQL でも Connect-RPC でも同じ方法で成立する。
どちらも標準の `http.Handler` を包むからであり、現在の[admin-bff/cmd/admin-bff/main.go](../../services/admin-bff/cmd/admin-bff/main.go)でも既にその形で動いている。
この等価性は切替の根拠ではなく、切替後も変わらない前提として記録する。

## 代替案と検証

- Wantedly の `proto-graphql-js` のように、`.proto` から GraphQL スキーマを自動生成する変換基盤を自作する案は採用しない。
  変換基盤自体の保守がビジネス価値を生まない負債になるためである。
  N+1 問題は自動生成だけでは解決せず、別途 DataLoader 相当の実装が必要になる点も採用しない理由に数える。
- GraphQL(gqlgen)を維持し、`autobind` で型を直接マッピングする案も検討した。
  変換コードは減らせるが、スキーマ言語自体の二重管理(`.proto` と `.graphqls`)は残るため採用しない。
- 今のうちに切り替える根拠は、消費するクライアントがまだ無く、移行コストが今は最小だからである。
  クライアントが増えてから切り替える判断も当時はあり得たため、本 ADR はその案を「今は選ばない」として記録する。
  クライアントが増え、クライアントごとに異なるフィールド取得が必要になったときは、GraphQL の再導入をあらためて検討する。
- Connect-RPC のうち、ブラウザから直接読める JSON モードを主に使う案にし、grpc-web プロトコルをあえて選ぶ案は採用しない。
  grpc-web が実務上有効になるのは、モバイルクライアントと同じ `.proto` 契約を共有したい・ブラウザでもサーバーストリーミングを使いたい・大きいバイナリペイロードを扱う・社内に gRPC 向けミドルウェアが既に整っている、といった条件が実在する場合である。
  admin-bff にはモバイルクライアントもストリーミングが必要な機能も大きいバイナリペイロードも無く、これらの条件はいずれも実在しない。
  「社内に gRPC 向けミドルウェアが既に整っている」場合にこの境界が価値を持つのは、Cognito のように誰かが既に作り切った仕組みを消費するだけで済む非対称性があるときである。
  このリポジトリでは `pkg/authmw`・`pkg/observability` を含め、その仕組み自体をこれから自分で用意する側であり、投資コストを回収できるだけのサービス数・呼び出し頻度がまだ無い。

## 影響・移行時に確認すること

- `proto/admin/v1/` を新設し、既存の `Query.me` 相当を RPC として定義する。
- `services/admin-bff` の `graph/`・`gqlgen.yml` ほか gqlgen 関連ファイルを削除し、Connect-RPC ハンドラに差し替える。
- [known-gaps.md](../architecture/known-gaps.md) の「GraphQL Playground が有効」行と、対応する [文書を確かめるテスト](../architecture/fitness-functions.md) を実装 PR で一緒に直す。
- [deferred.md](../architecture/deferred.md) の「GraphQL の DataLoader」行と「GraphQL から Connect-RPC への切替」行は、実装後に不要になるため削除する。
- 本 ADR が承認されたら、[ADR 一覧](README.md) の ADR 0007 の行を「置き換え済み」に更新する。
