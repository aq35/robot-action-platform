# 台帳の複式簿記を理解する

`ledger-service` のコードは複式簿記という数百年前からの記録方式に沿っています。
この文書は、複式簿記を知らない人が `internal/ledgercore` のコードと [ADR 0020](../adr/0020-ledger-journal-authority.md) を読めるようになるための最小限の前提知識です。
用語の正式な定義は [月額課金の用語](../glossary/billing-terms.md) と [信頼性と安全性](../glossary/03-reliability-and-safety.md) にあり、ここでは重複して定義しません。

## お金の移動は、必ず2つの口座の変化として記録する

複式簿記では、1回のお金の移動を「片方の口座から減らし、もう片方の口座に増やす」という形で記録します。
[post_journal_entry.go](../../services/ledger-service/internal/ledgercore/post_journal_entry.go) では、片方を減らす側を debit(借方)、増やす側を credit(貸方)と呼んでいます。
これは簿記の資産・負債の正式な符号ルールを簡略化した呼び方で、このコードでは単に「減らす側・増やす側」という意味です。
1回の移動の記録そのものを「仕訳」と呼びます。定義は [月額課金の用語](../glossary/billing-terms.md) を参照してください。

## 仕訳は追記専用にする

一度記録した仕訳は書き換えたり消したりしません。
間違いに気付いたら、取り消す新しい仕訳を追加して訂正します。
この決定の理由と検証方法は [ADR 0020](../adr/0020-ledger-journal-authority.md) にあります。

## 「外部」も口座として表す

この台帳の API には、口座同士の送金(`PostJournalEntry`)しかありません。
外部(決済代行業者など)からの入金・出金に相当する専用の API はありません。
複式簿記では、外部を表す特別な口座を台帳の中に作り、「外部口座 ↔ 利用者の口座」への送金として入金・出金を表します。
台帳のコアがこの特別な口座の管理や決済連携を持たない理由は [ADR 0006](../adr/0006-ledger-core-internal-only-boundary.md) にあります。

## 整合性を確認する(リコンシリエーション)

各口座の残高は、その口座が関わる仕訳をすべて合計した値と一致するはずです。
この一致を定期的に確認する仕組みを、整合性監視・リコンシリエーションと呼びます。
現時点での実装状況は [既知のギャップ](../architecture/known-gaps.md) を参照してください。

## 読むと分かる記事

- [Build a Bank Ledger in Go with PostgreSQL](https://www.freecodecamp.org/news/build-a-bank-ledger-in-go-with-postgresql-using-the-double-entry-accounting-principle/) — このリポジトリとほぼ同じ技術構成(Go + PostgreSQL)で複式簿記台帳を実装する記事
- [Accounting for Developers(Modern Treasury)](https://www.moderntreasury.com/ebooks/accounting-for-developers) — エンジニア向けに複式簿記の考え方を説明する入門書
- [Double-entry accounting for engineers(Anvil)](https://anvil.works/blog/double-entry-accounting-for-engineers) — 最小実装を組み立てながら理解する記事

[全体アーキテクチャに戻る](../architecture/README.md)
