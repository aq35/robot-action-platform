# プロジェクト用語集

<!-- AUTO_IMAGE: glossary-top -->
<img src="../assets/glossary-top.webp" alt="" width="220" />
<!-- /AUTO_IMAGE -->

- [信頼性と安全性](03-reliability-and-safety.md)
- [ADR（アーキテクチャ決定記録）](architecture-decisions.md)
- [PRD（プロダクト要件文書）](prd.md)
- [月額課金の用語](billing-terms.md)
- [gRPC（サービス間の遠隔呼び出し）](grpc.md)
- [文書を確かめる仕組み（フィットネス関数・ラチェットなど）](docs-as-tests.md)

## 画像の追加・差し替え

| 表示先 | 置くファイルの例 |
| --- | --- |
| 用語集トップ | `docs/assets/glossary-top.png` |
| 信頼性と安全性 | `docs/assets/glossary-safety.gif` |
| 冪等性（Idempotency） | `docs/assets/glossary-idempotency.png` |
| gRPC の HTTP/2 と接続の再利用 | `docs/assets/glossary-http2.png` |
| gRPC の連想キーワード | `docs/assets/glossary-grpc-bond.png` |
| ADR（アーキテクチャ決定記録） | `docs/assets/glossary-adr.png` |
| Git コマンド逆引き集 | `docs/assets/git-guide.png` |
| 作業ブランチを初めて push する | `docs/assets/git-first-push.png` |

1. 表の名前で画像を保存します。同じ拡張子なら上書きし、拡張子を変える場合は旧ファイルも同じ PR で削除します。
2. 画像の変更を PR で `main` にマージします。Markdown の編集は不要です。
3. GitHub の Actions タブで **Update docs images** の結果を確認します。画像を削除した場合、対応する埋め込みも取り除かれます。

PNG、JPEG（`.jpg`・`.jpeg`）、GIF は可逆圧縮し、小さくなった画像と埋め込みの変更を自動でコミットします。
WebP は埋め込みのみ対応します。
ボットのコミットではワークフローは再起動しません。次に画像が変更されたときは既存画像も再チェックします。
