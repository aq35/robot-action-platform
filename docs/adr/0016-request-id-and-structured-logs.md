---
review_by: "2026-12-31"
---

# ADR 0016: リクエスト ID で操作をつなぎ、ログは JSON で出す

## ステータス

承認

分散トレース導入後の `X-Request-Id` と `trace_id` の関係は [ADR 0023](0023-payment-flow-observability.md) を参照。

## コンテキスト

admin-bff から ledger-service を呼ぶとき、2つのサービスのログを1件の操作として突き合わせる手段がなかった。
ログは `log.Printf` の文字列で、項目で検索できなかった。

## 決定

- すべてのサービスは、受け取った HTTP リクエストにリクエスト ID を付ける。呼び出し元が `X-Request-Id` を送っていればそれを使い、なければ新しく作る。
- リクエスト ID は、応答のヘッダー、すべてのログ、ほかのサービスへの HTTP と gRPC の呼び出しに付ける。
- ログは `log/slog` の JSON で出し、`service` と `request_id` を必ず含める。
- 呼び出し元が送ったリクエスト ID は、短い英数字と記号だけを受け付ける。それ以外は新しい ID に置き換え、ログに任意の文字列を書き込ませない。
- ヘルスチェック（`/health/...`）は、ロードバランサーが常に呼ぶので、アクセスログに書かない。
- 実装は [pkg/observability](../../pkg/observability/observability.go) に置き、全サービスで共有する(サービス数が増えても`pkg/`を使う限りこの決定は変わらない)。

## 理由と代替案

- **OpenTelemetry や AWS X-Ray で分散トレーシングをする**: 呼び出しの時間の内訳まで見えるが、コレクターやサイドカーの運用が要る。今はサービス数が少なく、呼び出しも1段なので、まずリクエスト ID で突き合わせる。サービスと呼び出しの段数が増えたときに導入を判断する。

## 影響

- ログの検索は、CloudWatch Logs Insights で `request_id` を条件にする。
- 動きは [observability_test.go](../../pkg/observability/observability_test.go) が確かめる。
