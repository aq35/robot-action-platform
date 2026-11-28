# ADR 0001: 初期アーキテクチャ方針

## ステータス

一部置き換え

## コンテキスト

学びの実践として、マイクロサービス構成のアプリをAWS上に構築する。

## 決定事項

- **モノレポ構成**: `services/`(Go, サービスごとに独立したgo.mod)と`infra/`(TypeScript CDK)を1つのリポジトリで管理する。
- **最初のサービスは常時稼働型(ECS/Fargate)**: `sample-service`はHTTP APIとして`/health`(認証不要)と`/me`(Cognito認証必須)を提供する。非同期・バッチ系サービスが必要になったら、その時点でLambdaスタックを追加する。
- **認証はAmazon Cognito**: User PoolはCDKで新規作成する。クライアントはHosted UI(OAuth2 Authorization Code + PKCE)でトークンを取得し、各サービスはALBの統合機能に頼らず、自前でJWTをJWKS経由で検証する。これにより、Web/モバイル/CLIなど任意のクライアントに対応できる。
- **ブランチ戦略はGitHub Flow**: `main`は常にデプロイ可能。長命の`develop`/`release`ブランチは作らず、`main`から切った短命ブランチをPR経由でマージする。
- **CI/CDの分担**: (この項目は [ADR 0002](0002-cicd-hybrid-pipeline.md) で置き換え)

## 影響

- 以下の2点は現行では[ADR 0002](0002-cicd-hybrid-pipeline.md)・[ADR 0003](0003-per-service-pipeline.md)の構成に置き換わっている(当時の構想として記録のみ残す)。
  - 新しいサービスの追加方法: 現行は`infra/lib/app.ts`の`SERVICES`に1行追加する([ADR 0003](0003-per-service-pipeline.md))。
  - デプロイトリガー: 現行はCodeStar Connectionではなく、GitHub ActionsのOIDC認証によるECR pushをEventBridgeで検知する方式([ADR 0002](0002-cicd-hybrid-pipeline.md))。
