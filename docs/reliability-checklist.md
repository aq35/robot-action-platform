# 無停止・べき等性 チェックリスト(6領域24項目)

複数国展開・台帳システムを見据えた「極限の無停止」「完全なべき等性」のための実務知見をチェックリスト化したもの。各項目の実装状況を記録し、実装したら更新する。凡例: ✓ 対応済み / △ 部分対応・方針のみ / ✗ 未対応 / — 対象自体が未設計で評価不能。

表の判定は項目ごとに確認する。設定済みでも、設計上の条件が残っている場合や障害時の挙動が未検証の場合は △ とする。

## 1. API・クライアント境界（冪等性・無停止）

| 項目 | 状況 | 備考 |
|---|---|---|
| 冪等性キー仕様統一 | △ | キーは `idempotency_keys` に永続化。保持期間、期限後の再送の扱い、安全な削除方法は未設計 |
| 並行リクエスト(In-Flight Collision)の挙動 | ✓ | 同一キーが`in_progress`中に2回目が来たら`codes.Aborted`を返す(リトライを促す)。「完了を待機して同じ結果を返す」方式は未実装 |
| ペイロード不一致検知(Request Hash) | ✓ | SHA-256でリクエスト内容をハッシュ化し、同じキーでハッシュが違えば`codes.InvalidArgument` |
| タイムアウト・リトライ予算の階層設計 | △ | `admin-bff` の `/query` は8秒、HTTP クライアントと台帳 HTTP はともに5秒。応答に必要な余裕と再試行予算は未設計。台帳 gRPC の3秒は別経路 |

## 2. アプリケーション・ランタイム（Go/ECS の無停止）

| 項目 | 状況 | 備考 |
|---|---|---|
| Graceful Shutdownのシーケンス | ✓ | `pkg/httpserver.Run`: SIGTERM受信→readiness falseに→猶予期間待機→`srv.Shutdown`→クリーンアップ(DBプール・gRPCサーバーのクローズ)。ECSの`stopTimeout`は120秒(Fargate最大値)に設定 |
| コンテナシグナル伝播(exec形式ENTRYPOINT) | ✓ | 3サービスとも`ENTRYPOINT ["/service"]` |
| CPUスロットリング対策(automaxprocs) | ✓ | 3サービスとも`_ "go.uber.org/automaxprocs"`を`main`でblank import |
| ヘルスチェック分離(Liveness/Readiness) | ✓ | `/health/live`(プロセスが生きているか)と`/health/ready`(トラフィックを受けてよいか)を分離。`ledger-service`のReadinessはDBへの2秒pingも含む。ALBのヘルスチェックは`/health/ready`を見る |

## 3. データベース・台帳コア(Aurora PostgreSQLの無停止・整合性)

| 項目 | 状況 | 備考 |
|---|---|---|
| 無停止マイグレーション規約(Expand&Contract, CONCURRENTLY, squawk) | △ | 方針はADR 0004に記載。CIでの危険DDL自動ブロック(squawk等)は未導入 |
| lock_timeout / statement_timeout | ✓ | アプリの通常接続は`pgxpool`の`RuntimeParams`で`statement_timeout=5000ms`/`lock_timeout=2000ms`。マイグレーション実行時は接続文字列に`lock_timeout=2000ms`を付与し、本番クエリをブロックする前に失敗させる |
| Read/Writeコネクションプールの分離 | ✗ | `infra/lib/database-stack.ts`は`writer`のみでreaderインスタンス自体が存在しない |
| フェイルオーバー時の再接続 | △ | 接続プールの寿命・アイドル時間・ヘルスチェック間隔は設定済み。ライター切り替え時の失敗と復旧時間は未検証。[ADR 0012](adr/0012-aurora-connection-lifetime.md) |
| 肥大化防止(宣言的パーティショニング) | ✓ | `journal_entries`を`created_at`で月次パーティショニング。マイグレーション実行時点を基準に前後5ヶ月分のパーティションを作成。**パーティション自動作成バッチ(pg_partman等)は未実装** — 窓が切れる前に手動でマイグレーションを追加する必要がある |
| 楽観/悲観ロック(デッドロック防止) | ✓ | `PostJournalEntry`が口座IDの昇順で`SELECT ... FOR UPDATE`し、2口座間の同時振込が逆順にロックすることを物理的に防ぐ |

## 4. 非同期処理・イベント駆動(Outboxのべき等性)

| 項目 | 状況 | 備考 |
|---|---|---|
| Transactional Outboxパターン | △ | **書き込み側のみ実装**: `journal_entries`への記帳と同じトランザクションで`outbox_events`にINSERTする(`writeOutboxEvent`)。ポーリング/CDCでEventBridge等へ発行するワーカーは未実装 |
| コンシューマー側の完全べき等化 | ✗ | コンシューマー自体が存在しない |
| 可視性タイムアウト・ハートビート延長 | ✗ | SQS等のキューを使っていない |
| DLQ・Poison Pill隔離 | ✗ | 同上 |

## 5. リリース・障害対応・縮退運転

| 項目 | 状況 | 備考 |
|---|---|---|
| デプロイ/リリース分離(フィーチャーフラグ+自動ロールバック) | △ | `AppConfigStack`の土台はあるがフラグ未定義([ADR 0004](adr/0004-ledger-service-database.md))。CodeDeploy blueGreenのデプロイ戦略はあるが、CloudWatchアラーム連動の自動ロールバックは未設定 |
| グレースフル・デグラデーション(部分縮退) | ✗ | 外部決済・KYC・通知連携自体がまだ無い |
| カオスエンジニアリング・GameDay | ✗ | 未実施 |

## 6. データ整合性監視・災害復旧

| 項目 | 状況 | 備考 |
|---|---|---|
| 日次・リアルタイム突合(リコンシリエーション) | — | `journal_entries`はできたが、突合対象となる外部決済データ連携がまだ無い |
| マルチリージョンDR(RPO/RTO) | ✗ | 単一リージョン(`ap-northeast-1`)。Auroraの自動バックアップはデフォルト有効だが、保持期間・PITR手順は未文書化 |
| メンテナンスウィンドウ分離(セル単位) | — | 単一リージョンのため対象外 |

## 新たに増えた既知のギャップ(Area 1・3・4実装に伴う)

- **台帳 gRPC の呼び出し元制限**: ADR 0006 の実装状況として、内部用の `:9090` は公開 ALB に接続しておらず、許可した内部サービスだけに接続を制限する CDK 設定は未実装。

- **`ledgercore`パッケージに自動テストがない**: `PostJournalEntry`のべき等性・ロック順序ロジックはPostgres接続が必要なため、ユニットテストでは検証できていない(実行環境にDockerが無く、testcontainers等でのDB統合テストが組めなかった)。
- **In-Flight Collisionは「待機」ではなく「リトライ指示」**: 同時に同じIdempotency-Keyで呼ばれた場合、後発のリクエストは最初の処理の完了を待たずに`codes.Aborted`を返す。呼び出し元はリトライする必要がある。
- **Outboxの発行ワーカーが無い**: `outbox_events`に書き込まれたイベントは、現時点では誰にも読まれない(ポーリングワーカー・EventBridge連携が未実装)。
- **`business_date`列は未追加**: [ADR 0008](adr/0008-global-expansion-readiness.md)で要求していた、タイムゾーンを考慮した業務日付は`journal_entries`に持たせていない(`created_at`のみ)。
