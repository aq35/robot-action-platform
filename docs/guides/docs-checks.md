# ドキュメントの自動チェック

**規則は文書に書き、CI はその文書を読んで確かめる。** 規則を変えるときは、スクリプトではなく文書の表を直す。
PR ごとに [check_docs.py](../../.github/scripts/check_docs.py) が `docs/` とリポジトリ直下の README.md を検査する。
スクリプト自体の正しさは [test_check_docs.py](../../.github/scripts/test_check_docs.py) で確かめる。

## 検査の一覧

| 検査 | 対象 | 結果 |
| --- | --- | --- |
| 「使わない表記」が使われている | 追加・変更した行 | エラー |
| 状態ラベルが4種類以外 | 追加・変更した行 | エラー |
| 相対リンクのファイルや見出しが存在しない | すべての文書 | エラー |
| ADR の状態が未定義、一覧と本文が不一致、または置き換え先が無効 | すべての ADR | エラー |
| `docs/` 直下に README.md 以外の文書がある | `docs/` 直下 | エラー |
| `covers` のパターンに一致するファイルがない | `covers` を持つ文書 | エラー |
| 下書きの PRD や提案中の ADR に `review_by` がない | PRD・ADR | エラー |
| `covers` のコードが変わったのに文書が変わっていない | `covers` を持つ文書 | 警告 |
| `review_by` の期限を過ぎている | `review_by` を持つ文書 | 警告 |
| 1行に読点が5つ以上ある（表を除く） | 追加・変更した行 | 警告 |
| 文書が100行を超えている | 変更した文書 | 警告 |

用語と状態ラベルは [ドキュメントの書き方](writing-docs.md)、ADR の状態名は [ADR 一覧](../adr/README.md#adr-の状態) の表から読み取る。
用語などの検査を追加・変更した行だけにしているのは、古い文書をまとめて直さなくても PR が通るようにするためである。

## 文書の先頭に書くメタデータ

```yaml
---
covers:                          # 現状の文書: 説明しているコードの範囲
  - services/ledger-service/internal/db/**
review_by: "2026-12-31"          # 下書きの PRD・提案中の ADR: 見直し期限
---
```

`covers` には、文書が値や動きを書き写しているコードだけを書く。広く書きすぎると、関係のない PR でも警告が出る。
警告が出ても文書の更新が不要なら、PR の説明にその理由を書いてマージしてよい。

## 手元で実行する

```bash
python3 .github/scripts/check_docs.py origin/main
python3 -m unittest discover -s .github/scripts
```
