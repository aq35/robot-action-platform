# ワークロードに合わせた実行基盤の選び方

現行サービスの配置方針は [ADR 0013](../adr/0013-workload-placement.md) を参照する。

サービスや処理ごとに、実行時間、接続の寿命、必要なメモリ、依存先の容量から実行基盤を選ぶ。
新しいサービスでは、最初の業務フローに必要な実行基盤だけを用意する。

## ワークロードごとの配置

初期配置は、実行時間の上限とばらつき、接続の寿命、初期化コストとピークメモリで判断する。

| 処理 | 初期候補と条件 |
| --- | --- |
| 短時間の HTTP API、BFF、読み取り中心の Admin API | Lambda を候補にする。入口から依存先までの期限をそろえ、同時実行の上限で下流を保護する |
| Webhook 受信 | Lambda で署名を検証し、後続処理が必要なら永続キューに受け付けてから成功を返す。再配信時も処理結果が重複しないようにする |
| PostgreSQL を使う台帳コア | このリポジトリでは既存の Fargate と内部 gRPC を出発点にする。Lambda に載せる場合は接続予算、経路、認証、ドライバーとプールの挙動を先に負荷試験する |
| 翻訳、帳票生成など、実行時間がばらつく処理 | API と分離し、ジョブを永続化してから `202 Accepted` と状態確認用の ID を返す。各ジョブが実行時間とメモリの範囲に収まるなら Lambda ワーカー、長時間・大容量・常駐が必要なら Fargate などを選ぶ |
| 長寿命の双方向接続 | Fargate または接続を維持するマネージドサービスを候補にする。受付やメッセージごとの処理には Lambda を使う構成も取れる |

Lambda は実行環境を複数の呼び出しで再利用できるが、同時実行の増加に伴って DB 接続数が増え得る。
RDB を使う場合は、関数の同時実行、環境ごとのプール上限、既存サービスが使う接続数から接続予算を決める。
RDS Proxy は接続を共有・制御する選択肢とし、セッション固定や Aurora の自動停止への影響も比較する。
データストアの変更は、台帳の整合性・記帳契約・移行コストを含めて別途判断する。

同期 API の期限は、利用者の待ち時間の目標と経路上の最も短いタイムアウトから決める。
Lambda の実行上限まで同期で待てる前提は置かず、期限内に終わりにくい処理を非同期に分ける。

[Lambda のクォータ](https://docs.aws.amazon.com/lambda/latest/dg/gettingstarted-limits.html) · [Lambda と RDS の接続](https://docs.aws.amazon.com/lambda/latest/dg/services-rds.html)

## Lambda の性能を測って改善する

1. **既存の Go サービスで初期化を測る。** 同じイメージと負荷を使い、コールド時・ウォーム時の初期化時間と利用者から見た p95・p99 を分けて記録する。イメージ、起動時の処理、依存先の遅延も確認し、言語だけで応答時間を見積もらない。Lambda Web Adapter の準備完了待ちも測定に含める。
2. **メモリを複数の設定で比較する。** Lambda はメモリに応じて CPU を割り当てる。ピークメモリ、実行時間、タイムアウト率、同じ件数を処理する費用を測り、目標を満たす設定を選ぶ。外部 I/O が支配的な場合は、メモリを増やしても大幅な短縮は期待しにくい。
3. **依存先に合わせてネットワークを選ぶ。** プライベートな台帳や Aurora に接続する関数は、到達性と接続許可を検証する。VPC 接続時に外部決済 API へも通信するなら、外向きの経路と費用を確認する。DynamoDB はアクセスパターンや整合性要件が合う場合の候補とし、起動時間だけで台帳の DB を変更しない。
4. **再利用できるクライアントをプロセス内で共有する。** Go の HTTP・gRPC クライアントや DB プールを、リクエストごとに作らず、同じ実行環境で再利用する。切断後の再接続、1呼び出しごとの期限、同時実行時のプール上限を確認する。利用者ごとの認証情報や処理状態はリクエスト単位で扱う。

最初は `sample-service` の HTTP 経路を測り、次に内部 gRPC や DB を使う経路を別に測る。
Fargate との比較では、同じ負荷と依存先で応答時間・エラー率・費用を記録する。

- [Lambda のベストプラクティス](https://docs.aws.amazon.com/lambda/latest/dg/best-practices.html)
- [Lambda のメモリ設定](https://docs.aws.amazon.com/lambda/latest/dg/configuration-memory.html)
- [Lambda から VPC 内のリソースにアクセスする](https://docs.aws.amazon.com/lambda/latest/dg/configuration-vpc.html)

## API の入口を選ぶ

入口は、呼び出し元の認証方式、公開範囲、流量制御、経路全体の応答期限に合わせて選ぶ。

| 対象 | 選択肢と条件 |
| --- | --- |
| 既存の Admin GraphQL | Fargate 上の Admin BFF を起点に、管理者専用のアクセス経路、MFA、操作・データ単位の認可を設計する |
| 新規の利用者向け HTTP API を Lambda で動かす場合 | Cognito などの JWT を入口で検証し、ルートごとの流量を制御したい場合は API Gateway HTTP API を候補にする。対象リソースへの操作権限はアプリで確認する |
| CloudFront からのみ呼ぶ Lambda API | 関数 URL と CloudFront の OAC を候補にし、関数 URL を `AWS_IAM` に設定して直接アクセスを制限する。利用者の認証・認可は別に組み込み、POST / PUT のペイロード署名要件も検証する |

API Gateway のスロットリングは流量を抑えるための仕組みであり、費用の上限にはならない。
入口ごとの費用に加え、Lambda の実行、転送、必要な監視や防御の費用を比較する。
重い集計や CSV 出力は、入口を変えて待ち時間を延ばすより、非同期ジョブとして扱う。
CloudFront を使う場合、認証済み利用者ごとに内容が異なる API 応答は共有キャッシュから除外する。

- [API Gateway HTTP API の JWT オーソライザー](https://docs.aws.amazon.com/apigateway/latest/developerguide/http-api-jwt-authorizer.html)
- [HTTP API のスロットリング](https://docs.aws.amazon.com/apigateway/latest/developerguide/http-api-throttling.html)
- [CloudFront から Lambda 関数 URL へのアクセス制限](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/private-content-restricting-access-to-lambda.html)
- [Admin コンソールの設計案](admin-console.md)

## 配置を見直す条件

Outbox 発行は元の業務データを持つサービスのワーカーが担う。決済通知の処理は業務サービス内の決済連携が担う。
どちらも API プロセスと分けて実行し、同時実行数と DB 接続予算を個別に制御する。独立した業務サービスや DB を増やす必要はない。
処理が短時間に収まり依存先の容量を守れる場合は Lambda を使える。常駐や長時間処理が必要なら Fargate を選ぶ。
どちらを使う場合も、再配送、前提待ち、キュー応答の条件は [ADR 0021](../adr/0021-cross-service-delivery.md) に従う。

利用者から見た応答時間、エラー率、依存先の負荷、月間総費用、運用負担を計測する。
目標を満たせないときや、長時間処理など新しい要求が加わったときに、同期処理の分離や実行先の変更を検討する。
