# ADR 0011: 認可はロール名ではなくpermissionベースで外部化する

## ステータス

承認。`pkg/authz`にCasbin(RBACエンジンをPBAC的に使う)のテンプレートを実装済み。どのサービスもまだ呼び出していない。

## コンテキスト

ロール・権限・アクセス範囲が将来頻繁に増減する前提での認可(authorization)設計について実務知見を共有してもらった。核心は「コードにロール名(`if role == "admin"`)を書かない」「判定はpermission(操作名)単位で行い、どのロールにどのpermissionを与えるかは外部化する」こと。

**前提の確認**: 現時点で`sample-service`/`ledger-service`/`admin-bff`はいずれも「有効なCognito JWTか(認証)」しか見ておらず、「誰が何をできるか(認可)」のロジック自体が存在しない(`ledger-service`の`/users/{id}`も、呼び出し元が本人かどうかのチェックすらしていない)。そのため、ここではまだ着手せず方針のみ記録する。

## 決定事項(将来、ロール・権限の差が必要になった時点で適用する)

- **コードにロール名を書かない**: `if user.Role == "admin"`のようなハードコードは禁止。コードは`authz.Can(ctx, userID, "ledger:approve_adjustment", resource)`のように**操作(permission)名**だけを判定する。
- **ロール→権限の対応関係は外部化する**。2つの選択肢:
  - **A: ポリシーエンジン**(Amazon Verified Permissions(Cedar)、またはCasbin/OPAを`pkg/`に組み込み) — 最も柔軟。ロール追加・権限変更がポリシー変更だけで完結し、再デプロイ不要。
  - **B: PBACのDBテーブル**(`roles` / `permissions` / `role_permissions`の多対多) — 外部サービスを増やしたくない場合。管理画面からロール作成・権限チェックだけで運用できる。
  - **実装はA/Bのハイブリッド**: CasbinのRBACエンジンを使うが、ポリシーの意味づけはPBAC的(`p`行=ロールへの権限付与、`g`行=ユーザーへのロール付与)にしている。`p, role:jp_finance_manager, ledger:approve_adjustment` / `g, user-123, role:jp_finance_manager`のように書く。
- **JWTに許可済み権限リストを詰める**: ログイン/BFF到達時に`permissions`(例: `["ledger:read"]`)と`country_code`を解決してトークンに含め、各サービスはトークンを見るだけで認可判定できるようにする(認証サーバーへの問い合わせ不要)。トークンの有効期限を短く(5〜15分)すれば権限変更も早く反映される。
- **行レベルアクセス制御は国コードをコンテキストに含める**: `user.allowed_countries`と`target.country_code`をポリシー判定の入力にし、「日本のCS担当は日本のユーザーしか見られない」を実現する([ADR 0008](0008-global-expansion-readiness.md)の`country_code`と連動)。

## 実装状況(スケルトン)

- `pkg/authz/model.conf`: Casbin RBACモデル(`g(r.sub, p.sub) && r.act == p.act`)。ロール名ではなく`permission`文字列(`ledger:approve_adjustment`等)で判定する。
- `pkg/authz/authz.go`: `New(adapter persist.Adapter) (*Enforcer, error)` — ポリシーの格納先は`persist.Adapter`で抽象化(file/string adapterは既製、DB/AppConfigバックエンドへの切替は後からadapterを差し替えるだけでよい)。`Can(ctx, userID, permission, resource)`で判定する。`resource`引数は将来のABAC的なコンテキスト(国コード等)用に予約してあるだけで、今のmatcherでは使っていない。
- `pkg/authz/middleware.go`: `RequirePermission(enforcer, permission)` — `authmw.RequireAuth`の内側で使うHTTPミドルウェア。
- `pkg/authz/authz_test.go`: ADR本文のサンプルポリシーをそのまま使った動作例兼テスト(`go test ./...`で実行される)。

## 影響

- どのサービスもまだ`pkg/authz`を呼び出していない(全サービスが「認証済みなら誰でも同じ権限」のままのため)。実際に権限差が必要になった最初のPRで、各サービスのハンドラに`RequirePermission`を差し込み、ポリシーの永続化先(今はファイル/文字列)をDBやAppConfigに切り替える。
- 現状の`ledger-service`の`/users/{id}`(本人以外も取得できる)は、認可の仕組みを実際に差し込むまでの既知の緩さとして扱う。
