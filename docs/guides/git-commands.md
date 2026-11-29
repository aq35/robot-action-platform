# Git コマンド逆引き集

<!-- AUTO_IMAGE: git-guide -->
<!-- /AUTO_IMAGE -->

このプロジェクトは GitHub Flow を採用しています。
`main` から短命な作業ブランチを作り、変更は Pull Request（PR）で `main` に取り込みます。

## 作業ブランチを作って PR を開く

`git status` で未コミットの変更を確認してから始めます。

```bash
git status
git fetch origin
git switch -c feat/add-idempotency-key origin/main
```

ブランチ名の例は `feat/`（機能追加）、`fix/`（修正）、`docs/`（文書）、`chore/`（設定・保守）です。

```bash
git status
git add -- path/to/file
git diff --cached
git commit -m "feat: べき等性キーのチェックを追加"
git push -u origin HEAD
```

`path/to/file` は変更したファイルに置き換えます。
GitHub で作業ブランチから `main` への PR を開きます。

PR を作成し、レビューと CI を確認して取り込む流れは [Pull Request を作成してマージする](github-pull-request.md) を参照してください。

コミットメッセージの形式と例は [コミットメッセージの書き方](git-commit-messages.md) を参照してください。

初回の push と追跡先の仕組みは [作業ブランチを初めて push する](git-first-push.md) を参照してください。

コミット前の確認手順と差分画面の操作は [ステージ済み差分のレビュー](git-staged-review.md) を参照してください。

## 作業ブランチに最新の main を取り込む

```bash
git fetch origin
git merge origin/main
```

競合が起きたら `git status` で対象を確認し、修正後に `git add -- path/to/file` と `git merge --continue` を実行します。
開始前に作業ツリーを空にしておけば、途中で取り込みを取りやめるときは `git merge --abort` を使えます。

取り込みが始まる前に止まった場合や、競合を解決する詳しい手順は [git pull が止まったときの対処](git-pull-conflicts.md) を参照してください。

## PR がマージされたら作業ブランチを削除する

ローカルとリモートの削除手順、取り込み済みかの確認方法は [作業ブランチを削除する](git-delete-branch.md) を参照してください。

## 困ったとき

| 状況 | 操作 |
| --- | --- |
| 誤って `main` で作業した | `git switch -c fix/my-work` で未コミットの変更とローカルコミットを作業ブランチへ引き継ぐ |
| 未 push の直前コミットを修正したい | 必要なファイルをステージし、`git commit --amend` |
| 未 push の直前コミットを取り消し、変更は残したい | 自分の作業ブランチで `git reset --soft HEAD~1`。変更はステージ済みのまま残る |
| ステージだけ解除したい | `git restore --staged -- path/to/file` |
| ファイルの未ステージ変更を破棄したい | `git diff -- path/to/file` で確認してから `git restore -- path/to/file` |
| 共有済みコミットを取り消したい | 作業ブランチで `git revert <commit>` を実行し、PR で取り込む |

`main` への直接 push、強制 push、`main` 上での `git reset --hard` は避けます。

画像を表示するには `docs/assets/git-guide.png` を追加します。[画像の差し替え手順](../glossary/README.md#画像の追加差し替え)
