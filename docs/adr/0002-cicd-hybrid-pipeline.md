# ADR 0002: GitHub Actions(CI)とCodePipeline(CD)のハイブリッド構成

## ステータス

承認(ADR 0001のCI/CD分担を置き換える)

## コンテキスト

ADR 0001では、CDK Pipelines(`aws-cdk-lib/pipelines`)の自己変異パイプラインがGitHubから直接ソースを取得する構成にしていた。しかしこれは「GitHub ActionsでCIをした後、CodePipelineでCD」という当初の要望とズレがあり、GitHub Actionsを経由せずCodePipelineが直接GitHubを見てしまう。また、CodePipeline内のCodeBuildが強いAWS権限(CloudFormationデプロイ権限)を持ったままGitHubソースを直接ビルドするため、「GitHubをマージできる人がそのまま本番を変更できる」という職務分掌上の弱点がある。

## 決定事項

- **役割分担**: GitHub Actions(CI)がテスト・Dockerビルド・ECRへのpushまでを担当。CodePipeline(CD)はECRへのpushイベント(EventBridge経由)をトリガーに、ECSへの実デプロイのみを担当する。
- **認証**: GitHub ActionsはOIDC(`GithubOidcRoleStack`で作成するIAMロール)でAWSに接続し、ECR pushのみ許可する。長期アクセスキーはGitHub Secretsに置かない。パイプラインの単位(サービスごとに独立)の詳細は [ADR 0003](0003-per-service-pipeline.md) を参照。
- **デプロイ戦略は切り替え可能**: `cdk deploy -c deploymentStrategy=rolling|blueGreen`で選択する(デフォルトは`rolling`)。
  - `rolling`: ECSネイティブのローリングデプロイ。CodePipelineの`EcsDeployAction`が`imagedefinitions.json`で新イメージを指定する。
  - `blueGreen`: CodeDeploy経由のBlue/Green。ALB上にblue/greenの2つのターゲットグループとテストリスナー(8081番)を用意し、CodeBuildが新タスク定義を登録して`taskdef.json`/`appspec.yaml`を生成、`CodeDeployEcsDeployAction`がトラフィックを切り替える。
- **本番デプロイ前の手動承認**: `cdk deploy -c manualApproval=false`で無効化できるが、デフォルトは有効(`ManualApprovalAction`をBuildとDeployの間に挿入)。
- **インフラそのもの(VPC/Cognito/ECSサービス定義/ALB)のデプロイ**は、このCodePipelineの対象外。引き続き`cdk deploy`で直接適用する(頻度が低いため、自動化は今後の課題とする)。

## 影響

- 初回デプロイ順序は [ADR 0003](0003-per-service-pipeline.md) を参照。
- 以降のアプリ更新は、`main`へのマージ→GitHub Actionsがイメージをpush→CodePipelineが(手動承認を経て)デプロイ、という流れになる。
- 台帳(DB)を持つサービスを追加する場合は、フィーチャーフラグとExpand & Contractパターンを別ADRとして追記する(現時点の`sample-service`はDBを持たないため対象外)。
