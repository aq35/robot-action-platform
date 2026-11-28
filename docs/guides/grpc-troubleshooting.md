# gRPC の通信トラブルの切り分け

admin-bff と台帳サービスは、同じリージョン内のプライベート経路で通信する構成を出発点にします。
障害時は、admin-bff と同じネットワーク条件から、実際の gRPC クライアントで残高照会を試します。
TCP 接続の確認に加え、RPC の応答まで確認すると、調べる範囲を絞れます。
gRPC の仕組みは [用語集の gRPC](../glossary/grpc.md) を参照してください。

| 症状 | 確認すること |
| --- | --- |
| TCP 接続ができない | 接続先の DNS、ポート、経路、セキュリティグループを確認する。ECS では、台帳側で admin-bff のセキュリティグループから台帳の gRPC ポートへの接続を許可する |
| TCP 接続はできるが RPC が失敗する | TLS の設定、認証エラー、プロキシの gRPC 対応を確認する。ALB で HTTP を終端する場合は、ターゲットグループのプロトコルバージョンと `grpc-status` の扱いを確認する |
| RPC がときどき遅くなる | admin-bff 側で RPC の遅延（p95・p99）とタイムアウト率を測り、取得できる場合は TCP 再送の増加と時間帯が重なるかを確認する |

## 期限と再試行

RPC には期限（デッドライン）を設定します。
残高照会のような再試行しても安全な操作は、一時的なエラーに限り、全体の期限内で間隔を空けて少数回再試行します。
記帳は、応答が届かなかった場合でも処理済みの可能性があります。
再試行するなら同じ冪等性キーを送り、台帳側で重複処理を防げることを確認します。

- [gRPC の期限設定](https://grpc.io/docs/guides/deadlines/)
- [gRPC のリトライ](https://grpc.io/docs/guides/retry/)
- [AWS ALB のプロトコルバージョン](https://docs.aws.amazon.com/elasticloadbalancing/latest/application/load-balancer-target-groups.html#target-group-protocol-version)
