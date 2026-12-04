# スマートフォン-ドローン間通信方式の技術調査

【案】本文書は技術調査であり、技術選定・実装方針を確定しない。[ADR 0042](../adr/0042-robot-remote-command-authorization-gateway.md)が決めた「クラウドAPI経由・直接接続の両対応」というMUST要件を実現するための、制約と実現可能性の調査結果を記録する。

対象はiPhone(iOS)とLinux搭載機器(ラズパイ相当)の間の通信。公式資料を優先し、技術的に可能なことと実際に検証済みのことを区別する。実機検証はまだ行っていない。
調査の裏付け・出典の詳細は[参考資料](drone-phone-comms-survey-references.md)、実験計画は[実験計画](drone-phone-comms-survey-experiments.md)を参照する。

## 通信方式の比較(未検証、机上調査のみ)

| 方式 | オフライン動作 | 同一LAN前提 | iOS側API | 備考 |
| --- | --- | --- | --- | --- |
| BLE(iPhoneがcentral、機体がperipheral) | 可(Bluetoothのみで成立) | 不要 | Core Bluetooth(`CBCentralManager`) | 機体側はLinuxのBlueZをGATTサーバとして使う想定。帯域は小さい |
| Wi-Fi・同一LAN(家庭のルーター等を介する) | 不可(ルーターが要る。インターネット自体は不要) | 必須 | `Network.framework`(`NWConnection`)、Bonjour探索にはLocal Network Privacyの許可が要る | 家庭内利用の既定経路として有力 |
| Wi-Fi・機体がアクセスポイントになる構成 | 可(機体とルーターのみで成立) | 不要(機体のAPに接続) | `NEHotspotConfiguration`でSSID・パスフレーズを指定し参加 | 要ユーザー操作・権限(Hotspot Configuration capability) |
| Apple独自のP2P(MultipeerConnectivity等) | 可 | 不要 | `MultipeerConnectivity` | **Apple製品間専用**。Linux機体とは相互接続できない(下記参照)。採用候補から外す |

この表の数値・性能は書かない。性能の実測値は[実験計画](drone-phone-comms-survey-experiments.md)で確認する。

## iOS側の制約(公式資料ベース)

- **MultipeerConnectivityはApple機器専用**。Appleのフォーラム回答は、このフレームワークの通信プロトコルが文書化されておらず、Apple製品間でのみ動作するとしている。Linux機体との直接通信には使えない([参考資料](drone-phone-comms-survey-references.md)参照)。
- **機体がWi-Fiアクセスポイントになる構成**は、iOS側で`NEHotspotConfiguration`を使い、SSID・パスフレーズを指定して参加させる(WPA/WPA2 personalはパスフレーズ8〜63文字)。Xcodeで「Hotspot Configuration」capabilityの有効化が必要。接続後にサービスへ到達するには`NWConnection`や`URLSession`の`waitsForConnectivity`のような、接続性を待つAPIを使うようAppleが案内している。
- **同一LAN探索(Bonjour)にはLocal Network Privacyの許可が要る**。iOS 14以降、`Info.plist`に`NSLocalNetworkUsageDescription`を追加し、ユーザーが許可しないとローカルネットワークへのアクセスが成立しない。
- **バックグラウンドでの通信は大きく制限される**。Core BluetoothのBLE central/peripheralロールは`bluetooth-central`/`bluetooth-peripheral`のバックグラウンドモードを有効にすれば、接続の確立・特性の読み書き等の継続は可能。ただしスキャン間隔の低下、ローカル名のアドバタイズ省略など複数の制約がある(詳細は[参考資料](drone-phone-comms-survey-references.md))。**Wi-Fiソケット通信はアプリがサスペンドされると継続できない**。フォアグラウンド常駐が前提になる設計を想定する。
- **BLEの相互認証(ペアリング/ボンディング)を明示的に開始するAPIはCore Bluetoothにない**。暗号化が必要な特性(`CBAttributePermissions`の暗号化フラグ)に実際にアクセスした時点で、OSが暗黙にペアリングを開始する、という報告がある(Apple公式ドキュメントでの明記は確認できていない)。

## Linux/Rust側のライブラリ

- **`bluer`**(BlueZのRustバインディング、Linux専用): GATTサーバ(peripheral)役割を公式にサポートしている。特性の読み書き・通知、アドバタイズも可能。安定版/実験的版の表明は確認できていない。
- **`btleplug`**: central役割専用。peripheral/GATTサーバの記述はなく、**本用途(機体側をGATTサーバにする)には使えない**。
- **機体のWi-Fiアクセスポイント化**は専用のRustクレートではなく、Linux側の`hostapd`・`NetworkManager`等のシステム設定で行う想定(未検証)。
- **将来の映像配信(WebRTC)**: `webrtc-rs`は開発元が「early stage」と明記し、新アーキテクチャへの移行途中。`str0m`はサーバ(SFU)用途での実績が中心で、ピアツーピア(ICE)経路の検証は薄いと自認している。どちらも初期リリースの必須要件にしない方針([業務シナリオ](../prd/schedule-robot-fleet-scenarios.md))と整合する。

## 技術的な制約一覧(まとめ)

- 同一LAN経由はルーター必須、機体AP方式はルーター不要だが`NEHotspotConfiguration`のユーザー操作が要る。
- Wi-Fi経路はアプリがフォアグラウンドである必要が強く、BLEより背景実行の制約が厳しい。
- BLEは帯域が小さく、将来の映像配信には使えない(机上の想定、実測はしていない)。
- MultipeerConnectivityは不採用(Apple専用)。
- 機体側をGATTサーバにするには`btleplug`ではなく`bluer`が必要。
- BLEの相互認証の正確な発火条件はApple公式資料で確認できていない。

[既知のギャップ](../architecture/known-gaps-schedule-robot.md)にも未検証事項を記録する。
