# AGENTS.md

このリポジトリで作業する AI エージェント向けの指示。
規則の本体は `docs/` にある。ここでは書き写さず、どこを読むかと、エージェントが特に間違えやすいことだけを書く。

## 最初に読む

| 知りたいこと | 文書 |
| --- | --- |
| 何を重視し、何を捨てるか | [開発の指針](docs/README.md#開発の指針) |
| 文書の置き場所と書き方 | [文書の地図](docs/README.md#文書の地図)、[ドキュメントの書き方](docs/guides/writing-docs.md) |
| これまでの決定 | [ADR 一覧](docs/adr/README.md)。新しい構成を提案する前に、既存の ADR を確認する |
| 今動いているものと、穴 | [全体アーキテクチャ](docs/architecture/README.md)、[既知のギャップ](docs/architecture/known-gaps.md) |
| 文書の主張を確かめるテスト | [文書を確かめるテスト](docs/architecture/fitness-functions.md) |
| `infra/` の作業 | [infra/AGENTS.md](infra/AGENTS.md)。`cdk deploy` は実際の AWS を変えるので、実行前に必ず確認を取る |

## 判断と記録

- 重要な判断は会話に残さず、ADR に書いてから先へ進む。却下した案や「X が起きたら見直す」という条件も残す。
- 外から持ち込まれた知見が今の構成に一部しか当てはまらないときは、当てはまる部分・当てはまらない部分・その理由を書く。黙って採用も無視もしない。
- 判断を変えるときは、既存の ADR を書き換えず新しい ADR で置き換え、[ADR 一覧](docs/adr/README.md) の状態も更新する。
- [開発の指針](docs/README.md#開発の指針) と PRD は、ユーザーの価値観と事業の判断である。中身を変える前に確認を取る。

## エージェントが間違えやすいこと

- **混ぜない**: 1つの表のセルや節に、対象・手段・やり方を混ぜない。原則と具体例も混ぜない。
- **言い切りすぎない**: 確かめた範囲を超えて書かない。テストしていないことは「未検証」と書く。
- **書き写さない**: コードの値、API の形、スキーマを文書に写さない。場所をリンクで示す。
- **推測を事実として書かない**: 根拠のない数字や期間を置かない。推測で書いたものは、推測だと伝えて確認を取る。
- **文書とテストを一緒に直す**: 決定・要件・ギャップを変えたら、対応するテストも直す。ギャップのテストが「解消した」と落ちたら、[既知のギャップ](docs/architecture/known-gaps.md) の行を消し、テストを反転する。
- **理由のコメントを消さない**: `NOTE:` や ADR 番号を添えたコメントがあるコードは、一見むだに見えても意図がある。その文書を読んでから変える。整理のつもりで消さない。
- **確かめてから報告する**: テストは通ることだけでなく、違反を入れると落ちることも確かめる。

## 終える前に実行する

変えた範囲に応じて実行し、結果をそのまま報告する。

| 変えたもの | コマンド |
| --- | --- |
| `docs/`、`README.md` | `python3 .github/scripts/check_docs.py origin/main` |
| `proto/` | `python3 .github/scripts/gen_proto_docs.py`（生成物も一緒にコミットする） |
| `.github/scripts/` | `python3 -m unittest discover -s .github/scripts` |
| Go のコード | 変えたモジュールで `go vet ./... && go test ./...`。台帳は Postgres を使う受け入れテストも実行する（手順は [README](README.md#ローカルでの動作確認)） |
| `infra/` | `cd infra && npm run build && npm test && npx cdk synth --quiet` |

cdk-nag の基準（`infra/test/nag-baseline.json`）を `UPDATE_NAG_BASELINE=1` で更新するのは、違反を直したときか、増やす理由を PR に書けるときだけにする。
