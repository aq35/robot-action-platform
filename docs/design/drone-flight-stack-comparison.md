# 飛行スタック・開発プラットフォームの比較調査

【案】[ADR 0064](../adr/0064-drone-flight-control-boundary.md)・[機体評価案](drone-hardware-evaluation.md)に基づき、初期のF1（飛行シミュレーション）で検証する技術を絞る。
DR-08/12/13/15を対象とする。製品用の飛行スタック・機体・部品・飛行時の安全対応は決めない。
[技術調査基準](../guides/technical-research.md)に従い、2026-12-05に公式のシミュレーション、コンパニオンコンピューター、開発機材、ライセンス、APIの資料を確認した。

## 比較の軸

飛行スタック（ソフトウェア）、フライトコントローラー（ハードウェア）、開発機体（試験用の完成プラットフォーム）は別々に選定する。
最初の試験に最適な候補と、最終製品に適する候補は同じとは限らない。

```mermaid
flowchart TD
    R["Rust：行動実行・状態契約"] --> A["交換可能なアダプター"]
    A --> M["既存の模擬実機（F0）"]
    A --> P["PX4 シミュレーション（F1候補）"]
    A --> Q["ArduPilot シミュレーション（比較候補）"]
    P --> D["証拠を比較・採用判断"]
    Q --> D
    C["Crazyflie等の開発機材"] --> H["後続の機材評価"]
    D --> H
```

F1ではソフトウェア上のシミュレータだけを対象とする。実機接続や飛行を許可する図ではない。

## 比較表（公式資料に基づく机上調査）

| 評価軸 | PX4 | ArduPilot |
| --- | --- | --- |
| ソフトウェアシミュレーション | SITL、Gazebo等（P1） | SITL（Copter等の機体種別を模擬）（A1） |
| 制御基板を利用する模擬検証 | HITLの記載あり（P1） | Simulation on Hardwareの記載あり（A1） |
| Linuxとの責務分離 | コンパニオンコンピューターと独立FCの構成を明示（P2） | コンパニオンコンピューターのMAVLink接続を明示（A2） |
| インターフェース候補 | MAVLink、uXRCE-DDS（P2） | MAVLink（A2） |
| ライセンス | BSD 3-Clause（P3） | GPL-3.0-or-later（A3） |
| 室内認識の適合・安全性 | 未検証 | 未検証 |
| Rustとの実際の相互運用 | 未検証 | 未検証 |
| 対象機体・重量・消費電力 | 未検証 | 未検証 |
| 検証環境の構築・CI運用費用 | 未測定 | 未測定 |

ライセンスは上流本体についての記述。配布するファームウェア・依存物・変更物の条件は対象版・構成に即して確認する。GPLであることのみを理由に除外せず、別プロセスのRustアプリの扱いも自動的に結論づけない。
双方の故障時の動作・対応能力・実装差は現時点で評価しない。資料の存在は本プロジェクトの合格を意味しない。

## 開発プラットフォームの候補

| 候補 | 役割・判断 |
| --- | --- |
| 手元のPCのみ | F0/F1の第一候補。機材購入なしで契約を検証する |
| PX4/ArduPilot対応の既製FC・開発機 | F2以降の候補。対応版、供給、独立性、保守、構成を確認後に評価 |
| Bitcraze Crazyflieファミリー | 小型研究・室内位置認識の比較候補。専用クライアントと位置認識の体系がある（B1） |
| 自作機体・専用外装 | 製品の外観を実現するための将来候補。初期のF1には不要 |

Crazyflieの専用ファームウェア/クライアントはPX4・ArduPilotと同じ構成ではない。研究機を最終機体の代替として扱わない。
開発機材が小さいことだけでは安全性、Linux SBC搭載可否、意匠の実現性を保証しない。対象モデル・版・費用・実寸は今回未比較。

## 初期評価の提案

- PX4を最初のF1候補とする。理由はP1/P2/P3で確認した模擬環境と責務分離の資料、配布条件の見通し。評価の起点は調査に使用したv1.16系とする案。公式ガイドの版一覧にはv1.17がstableと表示されている（P1、2026-12-05再確認）。実装開始前に安定版の対応環境・保守状況を比較し、固定する版と理由を記録する。v1.16を最新版・採用版とはみなさない。
- ArduPilotは比較候補として残す。初回のPX4試験が合格しても、それだけで他候補より優れているとは判断しない。最終採用前に双方の必須条件・比較軸の証拠を照合し、差が判断を左右する場合は同条件で追加検証する。
- ROS 2を初期の行動実行に必須としない。既存の模擬基盤・Rustアダプターで足りるかを先に確認する。将来の認識処理に必要なら個別に比較する。
- 自前の低レベル飛行制御は初期対象外。既存スタックが要件を満たせないと判明した場合も直ちに自作せず、専門的な評価と代替方式の検討を行う。

[シミュレーション比較計画](drone-flight-stack-simulation-plan.md)の合格条件を満たすまでは採用決定しない。
飛行スタックの採用と、飛行安全の承認は別である。

## 一次資料・確認範囲

| ID | 資料・対象版 | 本文で確認した事項 |
| --- | --- | --- |
| P1 | [PX4 v1.16 Simulation](https://docs.px4.io/v1.16/en/simulation/) / Supported Simulators | SITL/HITL、Gazeboの対応 |
| P2 | [PX4 v1.16 Companion Computers](https://docs.px4.io/v1.16/en/companion_computer/) / Companion Computer Software | LinuxとFCの責務、MAVLink・uXRCE-DDS、SDK候補 |
| P3 | [PX4 upstream LICENSE](https://github.com/PX4/PX4-Autopilot/blob/main/LICENSE) / main | 本体のBSD 3-Clause |
| P4 | [PX4 v1.16 Developer Environment](https://docs.px4.io/v1.16/en/dev_setup/dev_env) / Supported Targets | OS・シミュレーション対象の表。Apple Silicon上の実動作は未確認 |
| A1 | [ArduPilot Copter Simulation](https://ardupilot.org/copter/docs/common-simulation.html) / 版指定なし | Copter等のSITL、Simulation on Hardwareへの案内 |
| A2 | [ArduPilot Companion Computers](https://ardupilot.org/dev/docs/companion-computers.html) / 版指定なし | MAVLinkによるFCとの連携 |
| A3 | [ArduPilot upstream README](https://github.com/ardupilot/ardupilot) / master系 | License節のGPL-3.0-or-later |
| B1 | [Bitcraze System overview](https://www.bitcraze.io/documentation/system/) / 版指定なし | Crazyflieファミリー、専用クライアント、位置認識の候補 |

確認日はいずれも2026-12-05。安定版・特定タグ・依存関係は検証開始時に固定し、版指定なしの資料を特定版の保証に読み替えない。
今回の探索範囲は上記の公式索引・関連資料。機材の個別データシート、詳細な障害対応、バージョンごとの実装差、価格・供給は未調査。検証結果は未取得。
