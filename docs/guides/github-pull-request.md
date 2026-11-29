# Pull Request を作成してマージする

作業ブランチのコミットを GitHub に送ったら、Pull Request（PR）を作り、レビューと CI の結果を確認してから `main` に取り込みます。

## 1. 作業ブランチを push する

```bash
git status --short --branch
git branch --show-current
git push -u origin HEAD
```

最後のコマンドは、現在地が自分の作業ブランチであることを確認してから実行します。
追跡先が設定済みなら通常は `git push` で送れます。[初回 push の詳細](git-first-push.md)

## 2. PR を作る

GitHub CLI に未ログインなら `gh auth login` を実行します。
作業ブランチにいる状態で、次のコマンドを実行します。

```bash
gh pr create --base main --web
```

ブラウザで取り込み先（base）が `main`、変更元（compare）が自分の作業ブランチであることを確認します。
タイトルに変更内容を書き、本文に自動表示される [PR テンプレート](../../.github/pull_request_template.md) に沿って、目的、主な変更、確認結果を記載します。
テンプレートはデフォルトブランチの `main` に入ると、ブラウザで新しい PR を作成するときに GitHub が読み込みます。
本文を確認して **Create pull request** を押します。
ターミナルから対話形式で作成する場合は `gh pr create --base main` を使います。

## 3. 差分、レビュー、CI を確認する

```bash
gh pr view --web
gh pr checks
```

ブラウザの **Files changed** で意図した差分だけが入っていることを確認します。
修正が必要なら同じ作業ブランチにコミットして `git push` すると、作成済みの PR に反映されます。
CI が失敗した場合は該当チェックのログを確認し、修正後の結果を見ます。

## 4. PR をマージする

必要なレビューとチェックがそろったら、PR 画面でリポジトリが許可する方法を選び、マージを確定します。
ターミナルで行う場合は、同じ確認を済ませたうえで `gh pr merge <PR番号>` を実行し、表示される案内に従います。
`<PR番号>` は実際の番号に置き換えます。

PR が **Merged** になったことを確認します。
手元に未コミットの作業がなければ、次のコマンドでローカルの `main` を更新します。

```bash
git switch main
git pull --ff-only origin main
```

使い終えた作業ブランチの削除手順は [作業ブランチを削除する](git-delete-branch.md) を参照してください。

[Git コマンド逆引き集に戻る](git-commands.md)
