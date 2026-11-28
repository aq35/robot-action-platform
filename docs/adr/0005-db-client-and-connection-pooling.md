# ADR 0005: DBクライアントの選択とコネクションプール設定

## ステータス

承認

## コンテキスト

GORM × RDS Proxyを実運用する際の典型的な落とし穴(ピン留め・暗黙トランザクション・コネクションリーク・接続チャーン)についての実務知見を共有してもらった。内容自体は有用だが、**この知見はそのままは適用できない前提のズレがある**ことをまず明記する。

- `ledger-service`は **GORMではなく`pgx/pgxpool`を直接使用**している([ADR 0004](0004-ledger-service-database.md))。
- DBへは **RDS Proxyを経由せず、Auroraクラスターのエンドポイントへ直接接続**している。

そのため、知見のうち「GORMのデフォルト挙動」「RDS Proxyのピン留め」に起因する項目は今のスタックには存在しない問題であり、コードに反映すると意味のない設定(存在しないProxy設定の言及など)になる。一方、「コネクションプールのチャーン防止」は`database/sql`系クライアント全般に通用する原理であり、`pgxpool`でも同じ理由で重要なので、これは反映した。

## 決定事項

### 今回のスタックには当てはまらない項目(将来GORM/RDS Proxyを導入する場合のために記録)

| 知見の項目 | 今のスタックでの扱い |
|---|---|
| `PrepareStmt: false` / `prefer_simple_protocol=true`(ピン留め回避) | GORM固有のオプションであり使用していない。また RDS Proxyを使っていないため「ピン留め」自体が発生しない。 |
| `SkipDefaultTransaction: true`(暗黙トランザクション回避) | GORMはCreate/Update/Deleteで自動的にトランザクションを張るが、pgxの`QueryRow`/`Exec`は暗黙にトランザクションを張らない。該当しない。 |
| セッション変数(`SET search_path`等)を書き換えない | 現状のクエリでは発行していない。将来マルチスキーマ構成にする場合に再検討。 |
| RDS Proxyの拡張ログ(Enhanced Logging)をOFFにする | RDS Proxy自体を使っていないため対象外。 |

**もし将来、Lambda化やコネクション数削減のためにRDS Proxyを導入する、または別サービスでGORMを使う場合は、このADRに戻って上記の対策を適用すること。**

**RDS Proxyがなくても先取りで適用した方がよいか: いいえ。** 上の2項目は「Proxy/GORM固有の問題を打ち消すための設定」であり、問題の原因そのものが今のスタックに存在しない。

- ピン留めは、Proxyが複数クライアントの接続を少数の実コネクションに**多重化**しているときに「このクライアントは多重化できずこの実コネクションに固定される」という現象。直接接続(今の構成)では多重化自体が存在しないため、ピン留めは原理的に発生しない。
- `pgx`はデフォルトでprepared statementをキャッシュして再利用する。Proxyがない直接接続ではこれは再解析・再プランニングを避けられる**パフォーマンス上のメリット**であり、`prefer_simple_protocol=true`を今つけるとこのメリットを理由なく捨てることになる。
- GORMの暗黙トランザクションは「GORMが安全側に倒してCreate/Update/Deleteを自動でBEGIN/COMMITする」という、そのライブラリ固有の設計。`pgx`の`Exec`/`QueryRow`はそもそも1文ずつ単独発行なので、回避すべき暗黙動作自体が存在しない。

### 今回のスタックにも当てはまり、反映した項目

- **コネクションプールのチャーン防止**: `services/ledger-service/internal/db/db.go`で`pgxpool.ParseConfig`を使い、以下を明示的に固定した。
  - `MaxConns: 10` / `MinConns: 2`(タスクあたりの接続数を固定し、頻繁な開閉を避ける)
  - `MaxConnLifetime: 15分`(根拠の見直しは [ADR 0012 の提案](0012-aurora-connection-lifetime.md) を参照)
  - `MaxConnIdleTime: 5分`
  - 理由: Aurora Serverless v2は最小容量(0 ACU)まで下がる構成にしているため、接続数が多すぎたり開閉が頻発したりするとスケーリングや認証処理のオーバーヘッドが無視できない。ECSタスクは`desiredCount: 1`なので、サービス全体でのプールサイズはこの設定がそのまま上限になる。
- **コンテキストの伝播**: HTTPハンドラは`r.Context()`をそのままDB呼び出しに渡しており、クライアント切断時にクエリも中断される。明示的なタイムアウト(例: 5秒)を追加するかどうかは、実際に遅いクエリが問題になった時点で再検討する(現時点では単純なCRUDのみのため見送り)。
- **トランザクションの使い方**: 現状は単一行のINSERT/UPDATE/SELECTのみで、複数テーブルを跨ぐ操作がないため`db.Transaction()`相当の仕組みは未導入。複数テーブル更新が必要になった時点で、pgxの`pool.Begin(ctx)` + `defer tx.Rollback(ctx)`パターン(エラー時に確実にロールバックする)を導入する。

### RDS Proxyを使わない理由(PostgreSQL/MySQLのどちらでも同じ判断基準)

RDS Proxyの必要性は**DBエンジンの種類ではなく、コンピュート側の接続パターン**で決まる。

- RDS Proxyの本質的な価値は「多数の短命なDB接続を少数の実コネクションに多重化する」こと。典型的にはLambdaのように呼び出しごとにコネクションを開きがちで、同時実行数が跳ねると`max_connections`を容易に超える構成で効く。
- `ledger-service`はECS Fargate(常駐プロセス)+ `pgxpool`(クライアント側で接続を再利用するプール)という構成。`MaxConns: 10`で上限を固定しており、頻繁な開閉も発生しない。Proxyが解決する問題がそもそも発生していない。
- 今の構成(`desiredCount: 1` × `MaxConns: 10`)ではAuroraへの接続数は最大10。Aurora PostgreSQL Serverless v2の`max_connections`に対して十分小さい。

**再検討するタイミング**: ①`ledger-service`やその他サービスをLambda化する、②ECSタスクを横にスケールして(`desiredCount`を増やして)タスク数×`MaxConns`がAuroraの上限に近づく、③アプリ側でフェイルオーバー時の接続切り替えを意識せずに済ませたい、のいずれかが発生した時点。

## 影響

- `services/ledger-service/go.mod`に変更はない(`pgxpool.ParseConfig`/`NewWithConfig`は既存の`github.com/jackc/pgx/v5`に含まれる)。
- サービスのタスク数を増やす場合、`MaxConns`の合計がAuroraの`max_connections`を超えないか確認すること(RDS Proxyを使わない前提のため、この上限管理はアプリ側の責任になる)。
