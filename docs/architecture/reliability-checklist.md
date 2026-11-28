---
covers:
  - services/ledger-service/internal/db/**
  - services/ledger-service/internal/ledgercore/**
  - pkg/httpserver/**
  - services/*/Dockerfile
  - infra/lib/database-stack.ts
  - infra/lib/services/fargate-service-stack.ts
---

# 無停止・冪等性 チェックリスト(6領域24項目)

複数国展開・台帳システムを見据えた「極限の無停止」「完全な冪等性」のための実務知見をチェックリスト化したもの。各項目の実装状況を記録し、実装したら更新する。凡例: ✓ 対応済み / △ 部分対応・方針のみ / ✗ 未対応 / — 対象自体が未設計で評価不能。

表の判定は項目ごとに確認する。設定済みでも、設計上の条件が残っている場合や障害時の挙動が未検証の場合は △ とする。

## 1. API・クライアント境界（冪等性・無停止）

| 項目 | 状況 | 備考 |
|---|---|---|
| 冪等性キー仕様統一 | △ | キーは `idempotency_keys` に永続化。保持期間、期限後の再送の扱い、安全な削除方法は未設計 |
| 並行リクエスト(In-Flight Collision)の挙動 | △ | 後発の依頼は先の処理の確定を待ち、同じ結果を返す（[受け入れテスト](fitness-functions.md#要件の受け入れ条件) で100件同時に確認）。先の処理が `lock_timeout` を超えた場合の応答は未検証 |
| ペイロード不一致検知(Request Hash) | ✓ | SHA-256でリクエスト内容をハッシュ化し、同じキーでハッシュが違えば`codes.InvalidArgument` |
| タイムアウト・リトライ予算の階層設計 | △ | `admin-bff` の `/query` は8秒、HTTP クライアントと user-service の HTTP はともに5秒。応答に必要な余裕と再試行予算は未設計。台帳 gRPC の3秒は別経路 |

## 2. アプリケーション・ランタイム（Go/ECS の無停止）

| 項目 | 状況 | 備考 |
|---|---|---|
| Graceful Shutdownのシーケンス | ✓ | [pkg/httpserver/run.go](../../pkg/httpserver/run.go) の `Run`: SIGTERM受信→readiness falseに→猶予期間待機→`srv.Shutdown`→クリーンアップ(DBプール・gRPCサーバーのクローズ)。ECSの`stopTimeout`は120秒(Fargate最大値)に設定 |
| コンテナシグナル伝播(exec形式ENTRYPOINT) | ✓ | 各サービスの Dockerfile は exec 形式の `ENTRYPOINT` を使う |
| CPUスロットリング対策(automaxprocs) | ✓ | 各サービスの `main` で automaxprocs を読み込む |
| ヘルスチェック分離(Liveness/Readiness) | ✓ | `/health/live`(プロセスが生きているか)と`/health/ready`(トラフィックを受けてよいか)を分離。`ledger-service`のReadinessはDBへの2秒pingと、gRPCサーバーが動いていることも含む（[readiness のテスト](../../pkg/httpserver/readiness_test.go)）。ALBのヘルスチェックは`/health/ready`を見る |

## 3. データベース・台帳コア(Aurora PostgreSQLの無停止・整合性)

| 項目 | 状況 | 備考 |
|---|---|---|
| 無停止マイグレーション規約(Expand&Contract, CONCURRENTLY, squawk) | △ | 方針はADR 0004に記載。CIでの危険DDL自動ブロック(squawk等)は未導入 |
| lock_timeout / statement_timeout | ✓ | アプリの通常接続は [db.go](../../services/ledger-service/internal/db/db.go) の`RuntimeParams`で`statement_timeout=5000ms`/`lock_timeout=2000ms`。マイグレーション実行時は接続文字列に`lock_timeout=2000ms`を付与し、本番クエリをブロックする前に失敗させる |
| Read/Writeコネクションプールの分離 | ✗ | [database-stack.ts](../../infra/lib/database-stack.ts) は`writer`のみでreaderインスタンス自体が存在しない |
| フェイルオーバー時の再接続 | △ | 接続プールの寿命・アイドル時間・ヘルスチェック間隔は設定済み。ライター切り替え時の失敗と復旧時間は未検証。[ADR 0012](../adr/0012-aurora-connection-lifetime.md) |
| 肥大化防止(宣言的パーティショニング) | ✓ | `journal_entries`を`created_at`で月次パーティショニング。マイグレーション実行時点を基準に前後5ヶ月分のパーティションを作成。**パーティション自動作成バッチ(pg_partman等)は未実装** — 窓が切れる前に手動でマイグレーションを追加する必要がある |
| 楽観/悲観ロック(デッドロック防止) | △ | `PostJournalEntry`は口座IDの昇順で`SELECT ... FOR UPDATE`する設計だが、A→BとB→Aを同時に行う逆向き振替のロック順序は未検証(既存の並行テストは同一キーの重複送信のみを検証)。[既知のギャップ](known-gaps.md#テスト) |

## 4. 非同期処理・イベント駆動(Outboxの冪等性)

| 項目 | 状況 | 備考 |
|---|---|---|
| Transactional Outboxパターン | △ | **書き込み側のみ実装**: `journal_entries`への記帳と同じトランザクションで`outbox_events`にINSERTする([post_journal_entry.go](../../services/ledger-service/internal/ledgercore/post_journal_entry.go) の`writeOutboxEvent`)。ポーリング/CDCでEventBridge等へ発行するワーカーは未実装 |
| コンシューマー側の完全べき等化 | ✗ | コンシューマー自体が存在しない |
| 可視性タイムアウト・ハートビート延長 | ✗ | SQS等のキューを使っていない |
| DLQ・Poison Pill隔離 | ✗ | 同上 |

## 5. リリース・障害対応・縮退運転

| 項目 | 状況 | 備考 |
|---|---|---|
| デプロイ/リリース分離(フィーチャーフラグ+自動ロールバック) | △ | `AppConfigStack`の土台はあるがフラグ未定義([ADR 0004](../adr/0004-ledger-service-database.md))。CodeDeploy blueGreenのデプロイ戦略はあるが、CloudWatchアラーム連動の自動ロールバックは未設定 |
| グレースフル・デグラデーション(部分縮退) | ✗ | 外部決済・KYC・通知連携自体がまだ無い |
| カオスエンジニアリング・GameDay | ✗ | 未実施 |

## 6. データ整合性監視・災害復旧

| 項目 | 状況 | 備考 |
|---|---|---|
| 日次・リアルタイム突合(リコンシリエーション) | — | `journal_entries`はできたが、突合対象となる外部決済データ連携がまだ無い |
| マルチリージョンDR(RPO/RTO) | ✗ | 単一リージョン(`ap-northeast-1`)。Auroraの自動バックアップはデフォルト有効だが、保持期間・PITR手順は未文書化。スタックを消しても DB は削除保護と最後のスナップショットで残る（[ADR 0017](../adr/0017-ledger-database-deletion-protection.md)） |
| メンテナンスウィンドウ分離(セル単位) | — | 単一リージョンのため対象外 |

未対応の項目の詳細は [既知のギャップ](known-gaps.md) にまとめている。
