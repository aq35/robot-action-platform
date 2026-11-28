# ADR 0004: `ledger-service`とデータベース・マイグレーション・フィーチャーフラグの土台

## ステータス

一部置き換え

## コンテキスト

現行の移行成果物と旧新互換性の規律は [ADR 0027](0027-compatible-database-releases.md) を参照。ユーザー管理(プロフィール)の`ledger-service`からの分離は [ADR 0019](0019-user-profile-service-boundary.md) を参照(本ADRの時点ではまだ分離前)。

台帳システムの最初の一歩として、ユーザー管理(Cognitoの認証情報とは別に、アプリ側が持つユーザープロファイル)を持つ`ledger-service`を追加する。これは当時の構成である。[ADR 0019](0019-user-profile-service-boundary.md)で`user-service`に分離済み。

DBを持つサービスが初めて登場するため、ADR 0003で予告していたMigrateステージの実装と、マイグレーションの仕組み自体を決める必要がある。将来のロジック切り替え(シャドーイング・カナリアリリース)に使うフィーチャーフラグの土台も、このタイミングで用意する。

## 決定事項

### データベース: 1サービス1DB、まずは専用クラスター

- `ledger-service`専用のAurora PostgreSQL Serverless v2クラスターを`DatabaseStack`で作成する(`infra/lib/database-stack.ts`)。`serverlessV2MinCapacity: 0`+自動一時停止で、低負荷時のコストを抑える。
- サービスが増えてDBを持つサービスが2つ目に達したら、「クラスターは1つ共有し、サービスごとにDatabase/ユーザーを論理分離する」構成への切り替えを検討する(コストとインフラ台数のトレードオフ)。台帳のように負荷・重要度が高いサービスは、その時点でも専用クラスターを維持してよい。
- DBへの接続許可はセキュリティグループ同士の参照ではなく、VPC CIDR範囲に対する許可にしている。理由: `FargateServiceStack`(サービスのSGを所有)と`DatabaseStack`(DBのSGを所有)が互いの値を参照し合うとCloudFormationスタック間の循環依存になり`cdk deploy`が通らないため。

### マイグレーション: 同一イメージに`migrate`サブコマンドを同梱

- マイグレーションSQLは`services/ledger-service/internal/migrations/*.sql`に置き、Goの`embed.FS`でバイナリに埋め込む([golang-migrate](https://github.com/golang-migrate/migrate)の`iofs`ソースドライバを使用)。
- 同じコンテナイメージが`ledger-service migrate`という引数で起動すると、HTTPサーバーの代わりにマイグレーションを実行して終了する。
- パイプラインの実行順序: **Source → Build → Approve → Migrate → Deploy**。Migrateステージは`ServicePipelineStack`内のCodeBuildが`aws ecs run-task`でこのイメージを一回限り実行し、`aws ecs wait tasks-stopped`で完了を待って終了コードを確認する。失敗したらパイプラインはそこで止まり、Deployには進まない(スキーマが古いまま新アプリが動く事故を防ぐ)。
- CodeBuildプロジェクト自体はVPC外で実行してよい(DBに直接つながるのはECSタスクの方で、CodeBuildはAWS APIを呼ぶだけ)。
- マイグレーションLint(squawk等による破壊的変更検知)は有用だが、ツールの導入方法を確認できていないため今回は実装せず、将来の改善項目として残す。

### フィーチャーフラグ: AWS AppConfigの土台のみ用意

- `AppConfigStack`(`infra/lib/appconfig-stack.ts`)で、リポジトリ共有の`Application`/`Environment`(production)だけを作成する。
- 実際のフィーチャーフラグ(`HostedConfiguration` + `type: FEATURE_FLAGS`)は、台帳ロジックを実際に切り替える改修が発生した時点で追加する。現時点では切り替えるべきロジックが存在しないため、架空のフラグを作らない。
- 将来ロジックを切り替える際の進め方(ペーストされた実務知見に基づく): ①Expand & Contractで新旧カラムを共存させる → ②フィーチャーフラグOFFのまま本番にデプロイ → ③シャドーイング(新ロジックを裏側で並行実行し結果を突合) → ④カナリア(社内→1%→10%→50%→100%)で段階的にON → ⑤安定後に旧コード・旧カラムを削除。

### 複数サービスをまたぐ改修時の鉄則(将来のため記録)

サービスA(呼び出し元)とサービスB(台帳側)の両方を変える場合は、受け手側(B)を先にデプロイして新旧両方のリクエスト形式を受け付けられる状態にし、送り手側(A)を後でデプロイする。切り戻しはAだけを戻せばよい。

## 影響

- `pkg/authmw`としてCognito JWT検証を共通化した(2サービス目の実装で重複が生じたため)。これにより各サービスのDockerビルドコンテキストはリポジトリルートになった(`docker build -f services/<name>/Dockerfile .`)。
- `ServicePipelineStack`に`migration`プロパティ(任意)を追加。DBを持つサービスだけMigrateステージが有効になる。
- 新しくDBを持つサービスを追加する手順: `infra/bin/infra.ts`の`services`配列にそのサービスの`database: { name: '...' }`を追加するだけで、`DatabaseStack`・secrets注入・Migrateステージが自動で組み立てられる。
