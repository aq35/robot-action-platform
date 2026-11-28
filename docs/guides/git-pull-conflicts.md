# git pull が止まったときの対処

<!-- AUTO_IMAGE: git-pull-conflicts -->
<!-- /AUTO_IMAGE -->

まず `git status` を実行し、ローカル変更を上書きするため取り込みが始まらなかったのか、取り込み中に競合したのかを確認します。

## ローカルの変更があるため取り込めない

`would be overwritten by merge` と表示され、`Unmerged paths` がなければ、取り込み前に止まっています。
`main` が fast-forward 可能な場合は、未追跡ファイルも含めて作業を退避し、最新の `main` から作業ブランチを作ります。

```bash
git status
git stash push -u -m "取り込み前の作業を退避"
git pull --ff-only origin main
git switch -c docs/resolve-pull
git stash apply 'stash@{0}'
```

各コマンドが成功したことを確認してから次へ進みます。
この例は退避前に `main` にいる場合の手順です。
`git stash list` で適用する退避が意図したものか確認してください。
`apply` 後に競合しても退避は残るので、作業が復元されるまで保持します。

### `--ff-only` は何をする？

`git pull --ff-only origin main` は、ローカルの `main` からリモートの `main` まで履歴が一本道なら、ローカルの `main` をその先へ進めます。
ローカル側にも独自のコミットがあって履歴が分岐している場合は、マージコミットを作らず停止します。
未コミットの変更を上書きする場合も止まるため、この手順では先に作業を退避しています。

連想語は「一本道・前進・停止」です。
一本道を先へ進む矢印と、履歴が分かれた地点の停止標識が目印になります。

<!-- AUTO_IMAGE: git-ff-only -->
<!-- /AUTO_IMAGE -->

画像は `docs/assets/git-ff-only.png` の名前で追加できます。

### `switch -c` は何をする？

`git switch -c docs/resolve-pull` の `-c` は `--create` の略です。
今いるコミットから `docs/resolve-pull` を作り、そのブランチに切り替えます。
この手順では、最新の `main` を出発点にして、退避した作業を新しいブランチで再開します。

連想語は「起点・枝分かれ・乗り換え」です。
今いる地点から新しい線路が伸び、その線路に乗り換える場面が操作に対応します。

<!-- AUTO_IMAGE: git-switch-c -->
<!-- /AUTO_IMAGE -->

## 取り込み中に競合した

```bash
git status
git diff --name-only --diff-filter=U
```

対象ファイルを開き、`<<<<<<<`、`=======`、`>>>>>>>` の間にある双方の変更を確認します。
必要な変更を組み合わせて保存し、マーカーをすべて取り除きます。
たとえば用語集の README で、リモート側に自動生成された画像タグがあり、手元で用語へのリンクを追加していたら、画像タグと新しいリンクの両方を残します。

```bash
git add -- docs/glossary/README.md
git diff --cached --check
git status
```

すべての競合を解決したら、`git status` が示す操作に合わせて続行します。

| 競合が起きた操作 | 解決後に行うこと |
| --- | --- |
| merge | `git merge --continue` |
| rebase | `git rebase --continue`。次のコミットで競合したら同じ手順を繰り返す |
| stash apply | ステージした内容を `git diff --cached` で確認し、通常どおり作業ブランチでコミットする |

取り込みを中止する場合は、進行中の操作に応じて `git merge --abort` または `git rebase --abort` を使います。

画像の連想語は「一本道・分岐・合流」です。
一本の線を進む場面と、分かれた二つの道をつなぎ直す場面が、履歴の違いを表します。
画像は `docs/assets/git-pull-conflicts.png` の名前で追加できます。

[Git コマンド逆引き集に戻る](git-commands.md)
