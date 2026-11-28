# 文書の地図

**文書は種類ごとのフォルダに置く。迷ったら、まず「何の種類か」を決める。**
書き方のルールは [ドキュメントの書き方](guides/writing-docs.md) を参照する。
最初にコードを動かすには [ローカルでの動作確認](../README.md#ローカルでの動作確認) を参照する。

## 種類と置き場所

| 種類 | フォルダ | 書くこと | 書かないこと |
| --- | --- | --- | --- |
| 要件 | [prd/](prd/) | 誰の何を解決するか、成功指標、受け入れ条件 | 構成や実装の選択 |
| 設計案 | [design/](design/) | まだ決めていない構成と検証の順番 | 決定済みの規則の書き写し |
| 決定 | [adr/](adr/README.md) | 1つの判断と、その理由・代替案 | 手順、現在の実装状況 |
| 現状 | [architecture/](architecture/README.md) | 今動いているもの、未実装のもの | 判断の理由（ADR へリンクする） |
| 用語 | [glossary/](glossary/README.md) | 言葉と人、取引の単位の意味 | 規則や手順 |
| 手順 | [guides/](guides/) | 操作の順番、文書の書き方 | 判断の理由 |

画像は `assets/` に置く。

## 文書どうしの関係

```mermaid
flowchart LR
  PRD[prd/ 要件] --> D[design/ 設計案]
  D -->|決まったら| ADR[adr/ 決定]
  ADR -->|実装したら| NOW[architecture/ 現状]
  G[glossary/ 用語] -.-> PRD & D
```

初めて読むときは、[全体アーキテクチャ](architecture/README.md)、[サービス群の共通要件](prd/global-service-platform.md)、[ADR 一覧](adr/README.md) の順に読む。
