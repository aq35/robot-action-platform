---
review_by: "2027-01-15"
---

# ADR 0033: GraphQL層から`pkg/authz`を呼ぶ`@auth`ディレクティブ

## ステータス

提案

本ADRは[ADR 0032](0032-admin-bff-graphql-for-production.md)が承認され、admin-bffの契約がGraphQLに戻ることを前提にしている。

## コンテキスト

[ADR 0011](0011-authorization-permission-based.md)は、認可を`pkg/authz`(Casbin、permissionベース)でAPIの契約形式に依存せず判定する方針を決め、実装済み。[ADR 0032](0032-admin-bff-graphql-for-production.md)でadmin-bffの契約をGraphQLに戻す場合、GraphQLスキーマ上で認可を宣言的に書きたいという実務上の要望がある。

## 決定

- GraphQLスキーマに`@auth(requires: "permission名")`ディレクティブを定義する。
- ディレクティブの実装は、`pkg/authz`の`authz.Can(ctx, userID, permission, resource)`を呼ぶだけの薄いアダプターとする。認可の判定ロジック自体はディレクティブ側に書かない。
- `userID`はGraphQLのコンテキストから取得する(本ADRの前提では[ADR 0031](0031-edge-auth-and-internal-service-auth.md)の内部ヘッダーの`sub`、または既存の`pkg/authmw`の検証結果のいずれかになるが、どちらを使うかはADR 0031の実装状況に依存する)。

## 理由と代替案

- **リゾルバ内で`authz.Can`を個別に呼ぶ案**: 各リゾルバに認可チェックを書き漏れるリスクがある。ディレクティブでスキーマ上に宣言することで、どのQuery/Mutationに認可が必要かがスキーマを見るだけで分かる。
- **GraphQL専用の認可ロジックを新たに作る案**: 棄却。[ADR 0011](0011-authorization-permission-based.md)の`pkg/authz`を再利用せず独自ロジックを作ると、契約形式ごとに認可の実装が分かれてしまい、ADR 0011の「契約形式に依存しない」という利点が失われる。

## 影響

- [pkg/authz](../../pkg/authz)自体の変更は不要(既存の`Can`関数をそのまま呼ぶ)。
- GraphQLスキーマ定義・ディレクティブの実装は、[ADR 0032](0032-admin-bff-graphql-for-production.md)のGraphQL移行作業と合わせて行う。
- [ADR 0011](0011-authorization-permission-based.md)自体は置き換えない。本ADRはその拡張として記録する。
