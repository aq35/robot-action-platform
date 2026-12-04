---
review_by: "2027-03-31"
---

# ADR 0051: ロボットエッジ(Rust/ラズパイ)をこのリポジトリで扱う方針とスコープ境界

## ステータス

提案

## コンテキスト

[docs/prd/schedule-robot-fleet.md](../prd/schedule-robot-fleet.md)の初期スコープ外は、これまで「ロボットの自律動作ロジック自体(エッジ側の責務とし、本要件はクラウド-エッジ間の分界点のみを定める)」としており、エッジ内部実装はこのリポジトリの対象外だった。
今回、実機ロボット(Raspberry Pi、Rust)を実際に動かして配送タスクを行わせることが目的として明確になり、エッジ側の実装もこのリポジトリで一元管理したい、という方針が示された。

エッジ側は、既存の`services/`(Go、ECS Fargateへデプロイするクラウドサービス、[ADR 0003](0003-per-service-pipeline.md)・[ADR 0013](0013-workload-placement.md))とは性質が異なる。クラウドにデプロイされるのではなく、物理ロボット上で動くバイナリ群であり、配布は[ADR 0048](0048-robot-ota-maintenance-and-zero-downtime-cloud.md)のOTA(IoT Jobs)経路を使う。既存のCI/CDパイプライン前提(ECRへのpush→CodePipeline)をそのまま当てはめると混乱するため、先に置き場所とビルド・配布の分界点を決める。

## 決定

- 新しいトップレベルディレクトリ`robot-edge/`に、Rustの単一Cargo workspaceを置く。ノード分割・内部構成は[ADR 0052](0052-robot-edge-cargo-workspace-and-nodes.md)以降が決める。
- `robot-edge/`は[ADR 0003](0003-per-service-pipeline.md)の「1サービス=1ECR=1パイプライン」の対象にしない。ECS Fargateへデプロイするサービスではないため、ECRリポジトリ・CodePipelineを作らない。
- CIは`.github/workflows/ci-robot-edge.yml`を新規に追加し、`cargo test`・`cargo clippy`の実行のみを行う薄いワークフローにする。既存の`service-release.yml`(docker build → ECR push)とは別物とし、流用・共有はしない。
- 実機への配布(デプロイ)は、新しい経路を作らず[ADR 0048](0048-robot-ota-maintenance-and-zero-downtime-cloud.md)のOTA(AWS IoT Jobs)をそのまま使う。クロスコンパイル済みバイナリ(または更新パッケージ)をOTA配信の対象物として扱う。
- [docs/prd/schedule-robot-fleet.md](../prd/schedule-robot-fleet.md)の初期スコープ外の該当行を改める: 「ロボットの自律動作ロジック自体」を対象外とする記述をやめ、「クラウド-エッジ間の契約は本PRD・[ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)等が定め、エッジ内部実装(Rust/ラズパイ)自体は`robot-edge/`以下の設計を扱う本ADR以降(0051〜)が定める」という書き分けに変更する。
- クラウド側(`services/`配下、Go)の既存ADR・実装は変更しない。クラウド-エッジ間の契約自体(proto/GraphQL、ADR 0047・0050)もこのADRでは変更しない。

## 理由と代替案

- **別リポジトリに分ける案**: 棄却(利用者の明示的な方針)。契約(`proto/schedulerobot`)とエッジ実装を同じリポジトリで追跡でき、両者の食い違いをレビューで検知しやすくなる利点を優先する。
- **`services/`配下にRustサービスとして追加する案**: 棄却。[ADR 0003](0003-per-service-pipeline.md)の前提(ECS Fargateへのコンテナデプロイ)に合わず、「サービス」という言葉の意味が混乱する。クラウドにデプロイされない物理デバイス向けコードは、明確に別のトップレベルディレクトリに置く。
- **既存の`service-release.yml`を流用する案**: 棄却。ECRへのpushやCodePipelineの起動を前提にした構成であり、OTA配布とは配布経路自体が異なる。別ワークフローとして薄く保つ。

## 影響

- 新規ディレクトリ`robot-edge/`の作成、`.github/workflows/ci-robot-edge.yml`の新規追加は実装PRで行う。本ADRはそれを含むREADME/CI構成の方針のみを決める。
- [docs/prd/schedule-robot-fleet.md](../prd/schedule-robot-fleet.md)の初期スコープ外の記述を本ADR承認後に更新する。
- [ADR 0052](0052-robot-edge-cargo-workspace-and-nodes.md)〜[ADR 0055](0055-robot-edge-offline-persistence-and-reconcile.md)が、`robot-edge/`内部の具体的な設計を定める。
