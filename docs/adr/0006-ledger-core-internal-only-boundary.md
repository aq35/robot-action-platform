# ADR 0006: 台帳のコア操作(仕訳・残高)は内部専用とする

## ステータス

承認。通信方式(gRPC)、テーブル設計(`accounts`/`journal_entries`/`idempotency_keys`/`outbox_events`)、記帳ロジック(べき等性・ロック順序・Outbox書き込み)まで実装済み。ネットワーク境界(セキュリティグループ制限)とOutboxの発行ワーカーは未実装([docs/reliability-checklist.md](../reliability-checklist.md)参照)。

## コンテキスト

台帳(Ledger)設計における実務知見を共有してもらった。核心は、台帳を「一番奥の金庫(コア)」として配置し、外部やフロントエンドが直接叩けないようにし、手前に窓口役のサービス(transaction-service / BFFなど)を置く、という境界線。

一方、現時点の`ledger-service`が持つのは`/health`, `/users/me`, `/users/{id}`という**ユーザープロフィール管理**だけで([ADR 0004](0004-ledger-service-database.md))、まだ仕訳(journal entry)や残高(balance)といった「台帳のコア」機能は実装していない。この2つの責務を混同しないことが重要。

## 決定事項

- **ユーザープロフィール管理(`/users/*`)**: Cognito認証を使い、外部(フロントエンド)から直接叩けるAPIのままでよい。口座やお金の動きを扱うわけではなく、サインアップ時のプロフィール情報(表示名など)に過ぎないため。
- **台帳のコア操作(将来追加するもの)**: 以下はすべて**内部専用**とし、インターネットから到達不可能にする。
  - 書き込み(Command): `PostJournalEntry`(仕訳の記帳。Idempotency-Key必須)、`CreateAccount`(台帳上の勘定口座の作成)
  - 読み取り(Query): `GetBalance`、`ListEntries`
  - これらのAPIには、ビジネスロジック(クーポン適用・決済代行連携など)を一切持たせない。「AからBへいくら動かす」という確定事実だけを受け付ける、純粋な記録エンジンに徹する。
- **呼び出し元の制限**: 台帳のコア操作を呼べるのは、特定の内部サービス(例: 将来の`transaction-service`)だけに限定する。フロントエンドやサードパーティから直接は呼べない。
- **ネットワーク境界**: 台帳のコア操作用のエンドポイントは、外部公開している既存のALB/リスナーには乗せない。実装時は以下のいずれかを選ぶ:
  - 同じ`ledger-service`に内部専用の別リスナー/ポートを追加し、セキュリティグループで呼び出し元サービスのみに制限する
  - 台帳のコア機能だけを別サービス(例: `core-ledger-service`)に分離し、`FargateServiceStack`の`internetFacing`をfalseにした内部ALB(またはECS Service Connect)で構成する
  - どちらにするかは、仕訳機能を実装するタイミングで決める(現時点では両方とも未実装のため、先取りで作らない)。

### 通信方式: ハイブリッド(書き込み・参照は同期gRPC、通知は非同期イベント)

- 台帳のコア操作(`PostJournalEntry` / `CreateAccount` / `GetBalance` / `ListEntries`)は**同期gRPC**で呼ぶ。理由: 呼び出し元(将来の`transaction-service`)は「この送金は成功したか」をリクエストの中で確定的に知る必要があり、非同期だとユーザー体験・エラーハンドリングが複雑になる。二重記帳はIdempotency-Keyで防ぐ。
- 記帳が成功した**後**に他システム(監査ログ・読み取りモデル更新・通知サービス)へ知らせる部分は、`ledger-service`がコミット後に発行する**非同期イベント**(EventBridge/SNS等)にする。台帳の責務でも即時性が必要な処理でもないため。
- 全部非同期にすると「成功/失敗をその場で知りたい」という台帳特有の要件に合わず、全部同期にすると通知のような重要度の低い処理まで台帳のレイテンシに乗ってしまう。

### 実装状況(スケルトン)

- `proto/ledger/v1/ledger.proto`: `LedgerService`のgRPC契約(`PostJournalEntry`/`CreateAccount`/`GetBalance`/`ListEntries`)。金額は`int64`の最小単位(例: セント)で持ち、浮動小数点は使わない。
- `pkg/ledgerpb/`: 上記からGo向けに生成したコード(`protoc` + `protoc-gen-go` + `protoc-gen-go-grpc`)。サービス間で共有するため`pkg/`配下に置く([ADR 0004](0004-ledger-service-database.md)と同じ理由)。
- `services/ledger-service/internal/ledgercore/`: 実際の記帳ロジック。`accounts`(ユーザー×通貨単位、[ADR 0008](0008-global-expansion-readiness.md))、`journal_entries`(月次パーティショニング)、`idempotency_keys`(べき等性)、`outbox_events`(トランザクショナルOutbox、書き込み側のみ)。口座ロックは常にID昇順で取得し、デッドロックを物理的に防ぐ。詳細は[docs/reliability-checklist.md](../reliability-checklist.md)を参照。
- `services/ledger-service/internal/grpcserver/`: `LedgerServiceServer`の実装が`ledgercore`を呼び出す。エラーは`ledgercore`のsentinelエラーからgRPCステータスコードへマッピングする(例: 残高不足→`FailedPrecondition`、In-Flight Collision→`Aborted`)。
- `ledger-service`は`:8080`(既存の公開HTTP API)と`:9090`(内部専用gRPC)を同時にリッスンする。**`:9090`は現時点でCDK側のALB/リスナーに一切接続されておらず、呼び出し元を制限するセキュリティグループも未設定** — 実際に`transaction-service`等を作って呼び出す段になったら、ADR本文の「ネットワーク境界」をCDKに実装する。

## 影響

- このADRに従った内部専用のネットワーク境界(セキュリティグループ制限)のCDK実装は、`transaction-service`等の実際の呼び出し元ができた時点で行う。
- `transaction-service`のような「窓口」サービスを追加する際は、[ADR 0003](0003-per-service-pipeline.md)のサービス単位パイプラインの原則に従い、独立したECR/パイプラインを持つ1サービスとして追加し、`pkg/ledgerpb`の生成済みクライアントコードを使って`ledger-service`のgRPCを呼ぶ。
- Outboxに書き込まれたイベントを実際にEventBridge等へ発行するワーカーは未実装([docs/reliability-checklist.md](../reliability-checklist.md) Area 4)。
