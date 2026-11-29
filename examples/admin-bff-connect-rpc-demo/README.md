# admin-bff Connect-RPC ブラウザクライアント例

参考実装のみ。Vue/React フロントエンドの実装自体は、[ADR 0007](../../docs/adr/0007-admin-bff-graphql.md) と [ADR 0029](../../docs/adr/0029-admin-bff-connect-rpc.md) の背景でスコープ外としたままです。

ここにあるのは、Connect-RPC(素のJSON over HTTP)をブラウザから呼ぶ最小例と、admin-bff とページが別オリジンのときに CORS がどう効くかの確認用セットです。認証をバイパスするコードはここには含めていません。GetMe は、有効な Cognito の JWT を渡さない限り常に `401` を返します。

## 使い方

```sh
./run.sh   # 起動(バックグラウンドで動き、すぐ戻る)
./stop.sh  # 停止
```

- `http://localhost:8080` で実物の `admin-bff`(`ADMIN_UI_ORIGIN=http://localhost:5500` 付き)が起動する
- `http://localhost:5500` で `vue-demo.html` を配信する
- ログは `admin-bff.log` / `static.log`、PID は `.run.pids` に書く(いずれも `.gitignore` 済み)

ブラウザで `http://localhost:5500/vue-demo.html` を開き、「GetMe を呼ぶ」を押します。

- トークン欄が空のままなら `401`(想定どおりの動作)
- 実在する Cognito ユーザープールが発行した JWT を貼ると、成功時のレスポンスを確認できる

起動方法とローカルでの制約は [README のadmin-bffを起動する](../../README.md#admin-bff-を起動する) を参照してください。
