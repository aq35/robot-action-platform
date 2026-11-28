# ADR 0013: 現行サービスの実行基盤は ECS Fargate を維持する

## ステータス

承認

## 決定と理由

現行の `sample-service`、`ledger-service`、`admin-bff`、`user-service`([ADR 0019](0019-user-profile-service-boundary.md)で分離)は ECS Fargate を維持する。
既存の CDK とサービス単位のデプロイ経路を使える。台帳の PostgreSQL 接続と内部 gRPC を維持したまま、業務フローの検証を進められる。

新規の短時間・ステートレスな処理では、期限と依存先の容量を満たすときに Lambda を選べる。
既存サービスの配置は、現在の構成で応答時間・費用・運用上の目標を満たせなくなったときに見直す。

[ワークロードごとの選定方法](../design/workload-placement.md)
