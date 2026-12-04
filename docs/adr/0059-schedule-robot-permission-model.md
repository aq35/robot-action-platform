---
review_by: "2027-03-31"
---

# ADR 0059: 本ドメインの権限はpermissionベースとし、ロール名を固定しない

## ステータス

提案

## コンテキスト

**2026-12-04、個人・家庭向けへの方針転換に合わせて例示ロール・permissionを見直した。**
企業向け旧版の業務シナリオは、テナント管理者・業務管理者・一般利用者・現場利用者・保守担当者という5つの役割を例示していた。個人・家庭向けの業務シナリオは、利用者本人・家族・ゲストという役割を想定する([docs/prd/schedule-robot-fleet-scenarios.md](../prd/schedule-robot-fleet-scenarios.md))。いずれの場合も、これをそのままコード上の固定ロール(enum等)として実装するかどうかを決める必要がある。
このリポジトリは既に[ADR 0011](0011-authorization-permission-based.md)で「コードにロール名を書かない。判定はpermission(操作名)単位で行い、どのロールにどのpermissionを与えるかは外部化する」という方針を決めている(Casbin、`pkg/authz`、AWS IAMのポリシーベースの考え方と同じ設計)。

## 決定

- 本ドメインも[ADR 0011](0011-authorization-permission-based.md)の既存の仕組み(`pkg/authz`、`authz.Can(ctx, userID, permission, resource)`)をそのまま再利用する。新しい認可の仕組みは作らない。
- コード・スキーマには「本人」「家族」「ゲスト」のようなロール名を固定で書かない。判定は次のようなpermission文字列単位で行う(具体的な命名・粒度は実装PRで調整する)。
  - `routine:read`・`routine:write`(Routineの作成・更新・削除、[ADR 0057](0057-work-plan-template-entity.md)改訂版)
  - `routine:execute`(手動実行、お試し実行)
  - `location:manage`(場所マスタの登録・更新、[ADR 0058](0058-site-floor-location-master-data.md)改訂版)
  - `robot:provision`(ロボット個体の登録、[ADR 0046](0046-robot-device-credential-lifecycle.md))
  - `robot:view_status`(ロボットの状態確認、家族・ゲストに許可する想定)
- [docs/prd/schedule-robot-fleet-scenarios.md](../prd/schedule-robot-fleet-scenarios.md)の「本人・家族・ゲスト」は、**上記permissionをまとめた「ロール」の例**として扱う(Casbinの`g`行、AWS IAMのロールに相当)。例えば「ゲスト」は`robot:view_status`のみ、「家族」はこれに`routine:execute`を加える、といった組み合わせを想定するが、具体的な初期値は実装PRで決める。役割名自体をシステムが固定の区分として強制しない。
- 企業向け拡張(`robot:maintain`・`robot:replace`・`alert:acknowledge`等)が必要になった場合は、再度permissionを追加する。仕組み自体(permissionベース)を変更する必要はない。
- 家庭内のプライバシー要件([ロボットの所有権ライフサイクルと家庭内のプライバシー](../prd/schedule-robot-fleet-ownership-and-privacy.md))が固まった時点で、カメラ・マイクの閲覧権限等に対応するpermissionを追加検討する。
- テナント内のロール・permission割り当ての管理方法(初期は[ADR 0011](0011-authorization-permission-based.md)が決めたPBAC的なCasbinポリシー、管理画面からの編集可否)は実装PRで決める。

## 理由と代替案

- **役割をコード上の固定ロール(enumやDBの区分カラム)として実装する案**: 棄却。[ADR 0011](0011-authorization-permission-based.md)が既に「ロール名をコードに書かない」方針を決めており、固定ロールにすると将来の役割の増減がコード変更を要する。
- **AWS IAMのようなポリシーエンジン(Amazon Verified Permissions等)への切り替え**: 今回は不要。[ADR 0011](0011-authorization-permission-based.md)が既にCasbinで同種の考え方を実装済みであり、本ドメインのために別のポリシーエンジンを導入する理由がない。

## 影響

- `routine:*`・`location:manage`・`robot:provision`・`robot:view_status`の具体的なpermission名・粒度は実装PRで調整する。
- 既存のGraphQLスキーマ([proto/schedulerobot/v1/schedulerobot.graphql](../../proto/schedulerobot/v1/schedulerobot.graphql))の`@auth(requires: ...)`は、本ADRのpermission命名に合わせて見直す([ADR 0057](0057-work-plan-template-entity.md)・[ADR 0058](0058-site-floor-location-master-data.md)のRPC追加と合わせて別コミットで反映)。
- テナントごとのロール編集UIの要否は実装PRで決める。[既知のギャップ](../architecture/known-gaps-schedule-robot.md)に記録する。
