# Welcome to your CDK TypeScript project

This is a blank project for CDK development with TypeScript.

The `cdk.json` file tells the CDK Toolkit how to execute your app.

## Useful commands

* `npm run build`   type-check the project
* `npm run watch`   watch for changes and type-check
* `npm run test`    perform the jest unit tests
* `npx cdk deploy`  deploy this stack to your default AWS account/region
* `npx cdk diff`    compare deployed stack with current state
* `npx cdk synth`   emits the synthesized CloudFormation template

## デプロイ済みサービスの公開 URL

リポジトリのルートから、対象サービスを指定します。
AWS CLI の認証情報には、対象スタックの `cloudformation:DescribeStacks` 権限が必要です。

```bash
infra/service-url.sh admin-bff
infra/service-url.sh user-service --profile my-profile --region ap-northeast-1
```

CloudFormation の `PublicUrl` が標準出力に1行で表示されます。
対象スタックが未作成の場合や公開 URL がない場合は、終了コードで失敗を返します。
