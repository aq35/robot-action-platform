---
review_by: "2027-03-31"
---

# ADR 0059: 本ドメインの権限はpermissionベースとし、ロール名を固定しない

## ステータス

提案

## コンテキスト

[docs/prd/schedule-robot-fleet-scenarios.md](../prd/schedule-robot-fleet-scenarios.md)の業務シナリオは、テナント管理者・業務管理者・一般利用者・現場利用者・保守担当者という5つの役割を例示した。これをそのままコード上の固定ロール(enum等)として実装するかどうかを決める必要がある。
このリポジトリは既に[ADR 0011](0011-authorization-permission-based.md)で「コードにロール名を書かない。判定はpermission(操作名)単位で行い、どのロールにどのpermissionを与えるかは外部化する」という方針を決めている(Casbin、`pkg/authz`、AWS IAMのポリシーベースの考え方と同じ設計)。

## 決定

- 本ドメインも[ADR 0011](0011-authorization-permission-based.md)の既存の仕組み(`pkg/authz`、`authz.Can(ctx, userID, permission, resource)`)をそのまま再利用する。新しい認可の仕組みは作らない。
- コード・スキーマには「テナント管理者」「業務管理者」のようなロール名を固定で書かない。判定は次のようなpermission文字列単位で行う(具体的な命名・粒度は実装PRで調整する)。
  - `schedule:read`・`schedule:write`(既存のGraphQL/proto草案で使用済み)
  - `job:advance`(既存)
  - `routine:read`・`routine:write`(Routineの作成・更新、[ADR 0057](0057-work-plan-template-entity.md)改訂版)
  - `site:manage`([ADR 0058](0058-site-floor-location-master-data.md))
  - `robot:provision`(ロボット個体の登録、[ADR 0046](0046-robot-device-credential-lifecycle.md))
  - `robot:maintain`(`MAINTENANCE`→`AVAILABLE`の復帰判定、[ADR 0048](0048-robot-ota-maintenance-and-zero-downtime-cloud.md))
  - `robot:replace`(代替機割り当ての確定、[ADR 0038](0038-robot-pooling-and-failover.md)・[ADR 0056](0056-cloud-authority-vs-physical-execution-state.md)の物理停止確認を含む)
  - `alert:acknowledge`(業務アラートの確認、[ADR 0043](0043-business-alert-and-system-error-separation.md))
- [docs/prd/schedule-robot-fleet-scenarios.md](../prd/schedule-robot-fleet-scenarios.md)の5つの役割は、**上記permissionをまとめた「ロール」の例**として扱う(Casbinの`g`行、AWS IAMのロールに相当)。テナントごとにこの組み合わせをカスタマイズできる(例: 小規模テナントが「業務管理者」と「保守担当者」を同一人物に割り当てる)ことを前提にし、役割名自体をシステムが固定の区分として強制しない。
- テナント内のロール・permission割り当ての管理方法(初期は[ADR 0011](0011-authorization-permission-based.md)が決めたPBAC的なCasbinポリシー、管理画面からの編集可否)は実装PRで決める。

## 理由と代替案

- **5つの役割をコード上の固定ロール(enumやDBの区分カラム)として実装する案**: 棄却。[ADR 0011](0011-authorization-permission-based.md)が既に「ロール名をコードに書かない」方針を決めており、固定ロールにすると将来の役割の増減(例: 「配送担当」と「清掃担当」を分けたい)がコード変更を要する。
- **AWS IAMのようなポリシーエンジン(Amazon Verified Permissions等)への切り替え**: 今回は不要。[ADR 0011](0011-authorization-permission-based.md)が既にCasbinで同種の考え方を実装済みであり、本ドメインのために別のポリシーエンジンを導入する理由がない。

## 影響

- `routine:*`・`site:manage`・`robot:provision`・`robot:maintain`・`robot:replace`・`alert:acknowledge`の具体的なpermission名・粒度は実装PRで調整する。
- 既存のGraphQLスキーマ([proto/schedulerobot/v1/schedulerobot.graphql](../../proto/schedulerobot/v1/schedulerobot.graphql))の`@auth(requires: ...)`は、本ADRのpermission命名に合わせて見直す([ADR 0057](0057-work-plan-template-entity.md)・[ADR 0058](0058-site-floor-location-master-data.md)のRPC追加と合わせて別コミットで反映)。
- テナントごとのロール編集UIの要否は実装PRで決める。[既知のギャップ](../architecture/known-gaps-schedule-robot.md)に記録する。
