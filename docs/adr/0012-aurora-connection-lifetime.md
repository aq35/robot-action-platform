# ADR 0012: 接続の寿命と Aurora の一時停止を分けて扱う

## ステータス

提案。ADR 0005 の接続寿命の根拠を見直す案。直接接続の方針を引き継ぐ前提とする。

## 背景と決定案

Aurora Serverless v2 の容量変更に先回りする目的で接続を張り直す必要はない。
接続の寿命はプール内の接続を更新するための設定とする。
フェイルオーバー後は新規接続がライターエンドポイントの新しい接続先へ到達し得るが、寿命の設定だけでは復旧時間を保証できない。

現行設定では最小容量が 0 ACU でも、稼働中の台帳がプールに最小2接続を維持し、readiness が DB に ping する。
稼働中に一時停止できる前提で費用を見積もらない。
本番用の readiness と検証環境の停止運用は、それぞれの目的に合わせて設計する。

## 検証

- 接続断・ライター切り替えを検証環境で起こし、失敗した要求、再接続までの時間、再送による二重記帳の有無を記録する。
- 検証環境で一時停止を狙う場合は、DB を参照するクライアントを止め、容量が 0 ACU になるかと復帰時間を測る。

[Aurora のライターエンドポイント](https://docs.aws.amazon.com/AmazonRDS/latest/AuroraUserGuide/Aurora.Endpoints.Cluster.html) · [Aurora の自動停止条件](https://docs.aws.amazon.com/AmazonRDS/latest/AuroraUserGuide/aurora-serverless-v2-auto-pause.html)
