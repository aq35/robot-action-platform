# 作業ブランチを初めて push する

<!-- AUTO_IMAGE: git-first-push -->
<!-- /AUTO_IMAGE -->

`git push -u origin HEAD` は、今いる作業ブランチのコミットを GitHub に送り、そのブランチの追跡先（upstream）を設定するコマンドです。
たとえば `feat/add-idempotency-key` にいる場合、通常は `origin` に同名のブランチが作られます。
そこから `main` への Pull Request（PR）を開けます。

## コマンドの読み方

| 部分 | 意味 |
| --- | --- |
| `git push` | ローカルのコミットをリモートへ送る |
| `-u` | `--set-upstream` の略。送信先のブランチをローカルブランチの追跡先に設定する |
| `origin` | 送信先リモートの名前。通常は clone 元のリポジトリ |
| `HEAD` | 現在チェックアウトしている位置。この手順では今いる作業ブランチを指す |

## 初回の push と PR

```bash
git branch --show-current
git remote -v
```

現在地が自分の作業ブランチで、`origin` の push 先が意図したリポジトリであることを確認します。
`main` が表示された場合や、ブランチ名が空の場合は、作業ブランチに移動してから進みます。

```bash
git push -u origin HEAD
git branch -vv
```

`git branch -vv` で、現在のブランチに `[origin/feat/add-idempotency-key]` のような追跡先が付いたことを確認できます。
この push で GitHub に送られるのはコミット済みの変更です。
PR は GitHub で別途開きます。

## PR のレビュー後に修正を送る

同じ作業ブランチで修正をコミットしたら、通常の設定では `git push` だけで同じリモートブランチへ送れます。
そのブランチから開いた PR に追加のコミットが反映されます。

[Git コマンド逆引き集に戻る](git-commands.md)
