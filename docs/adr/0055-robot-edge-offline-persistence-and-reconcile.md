---
review_by: "2027-03-31"
---

# ADR 0055: オフライン時のローカル永続化とReconcile

## ステータス

提案

## コンテキスト

[ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)は、クラウドが事前配布したJobを実機が受信・ACKし、一時的な通信断の間はローカルで進行を記録して復帰後に`ReconcileSteps`で事後同期する、という契約をクラウド側に定めた。本ADRは、[ADR 0052](0052-robot-edge-cargo-workspace-and-nodes.md)の`nodes/scheduler`・`nodes/cloud-sync`がこれをエッジ側でどう実装するかを決める。要件「自律動作・オフライン耐性」は、通信断だけでなく電源断(再起動)後の復元も含むと考える。

## 決定

- `nodes/scheduler`は、`cloud-sync`が受信した事前配布済みJob(ステップ配列・`job_version`・`current_step_index`等、[ADR 0053](0053-robot-edge-shared-types-from-proto.md)の型)をSQLiteファイルに保存する。再起動・電源断後も、直前のJob状態を復元できる。
- オフライン中にタッチパネルUIから受け付けた進行操作([ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)の「ローカル優先」)は、同じSQLiteに発生順で追記する。`cloud-sync`が再接続した時点で、記録された操作をまとめて`ReconcileSteps`としてクラウドへ送信する。
- クラウド側のCAS判定([ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md))で不一致が検知された場合、クラウドからの応答に従ってローカルの状態を上書きする。ローカルの記録を正本として押し通すことはしない(クラウドが正本であるという[ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)の「責務の整理」をエッジ側でも維持する)。
  - 例外として[ADR 0056](0056-cloud-authority-vs-physical-execution-state.md)が定める`irreversible`なStepは上書きしない。実機の報告を前提に、不一致を人間の確認対象として扱う。
- **ReconcileStepsの再送時の冪等性**: CASによる不一致の拒否は、順序や内容が食い違う要求を防ぐだけである。同一のローカル操作列を複数回送信してしまった場合の重複処理は、別途防ぐ必要がある。`cloud-sync`はローカルの各操作に一意な冪等性キーを持たせる(例: ロボットID・Jobの`job_id`・ローカル連番の組)。クラウド側は同じ冪等性キーの操作を2回確定させない。送信結果が不明な場合(タイムアウト等)の再送も、このキーで安全に繰り返せる。
- Jobの`expires_at`を過ぎた場合、ローカルでも当該Jobを破棄し、ローカルステータスを失敗扱いにする。クラウドへの報告は`cloud-sync`が再接続した時点で行う(新しい期限管理は作らず、[ADR 0039](0039-robot-two-layer-state-management.md)・[ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)の既存の期限をそのまま使う)。

## 理由と代替案

- **インメモリのみで永続化しない案**: 棄却。要件の「自律動作・オフライン耐性」には電源断後の再開が含まれると考える。揮発性メモリだけでは、再起動時にJobの状態(どのStepまで進んだか)を復元できない。
- **独自のバイナリ永続化形式を自作する案**: 棄却。SQLiteの方が実装・デバッグコストが低く、1機体が同時に持つJob数は小さい(予約1件につき1Job程度)ため、性能上もSQLiteで十分と考える。
- **ローカルの記録をクラウドより優先する(ローカルが正本になる)案**: 棄却。[ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)が既に「クラウドが正本、ローカル優先は一時的な通信断時のみの例外」と決めている。本ADRもこれを踏襲し、新しい正本を作らない(ただし[ADR 0056](0056-cloud-authority-vs-physical-execution-state.md)の`irreversible`なStepは例外)。
- **CASの不一致拒否だけで再送の安全性を確保する案**: 棄却。CASは「順序・内容が食い違う要求」を防ぐが、「同じ正しい操作列を2回送ってしまう」ケース(タイムアウト後の再送等)は防げない。冪等性キーを別途持たせる。

## 影響

- SQLiteの具体的なスキーマ(テーブル・カラム)・ファイルパス・サイズ上限/ローテーションは実装PRで決める。[既知のギャップ](../architecture/known-gaps-schedule-robot.md)に記録する。
- `ReconcileSteps`送信時のリトライ・冪等性(同じ操作列を二重送信しないこと)は、[ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)が定めるCASの仕組みで自然に防げる(不一致は拒否されるため)が、具体的な送信タイミング・バッチサイズは実装PRで決める。
