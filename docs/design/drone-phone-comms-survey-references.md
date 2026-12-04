# 参考資料・出典(スマートフォン-ドローン間通信調査)

[技術調査本体](drone-phone-comms-survey.md)の根拠一覧。公式資料からの引用・要約と、未確認事項を区別する。

## Core Bluetoothのバックグラウンド動作

出典: Appleの旧版ドキュメント(2013年更新のアーカイブページ、現行の[Core Bluetooth](https://developer.apple.com/documentation/corebluetooth/)ページでの再確認はできていない)。

- `bluetooth-central`モード: バックグラウンドでも周辺機器の発見・接続・特性の読み書きは可能。ただし`CBCentralManagerScanOptionAllowDuplicatesKey`は無視され、複数の発見イベントが1つにまとめられる。全アプリがバックグラウンドの場合、スキャン間隔が伸びる。
- `bluetooth-peripheral`モード: バックグラウンドでも読み書き・購読イベントの処理、アドバタイズの継続が可能。ただしローカル名(`CBAdvertisementDataLocalNameKey`)は無視され、サービスUUIDは「オーバーフロー領域」に置かれ、明示的にスキャンしている端末からしか発見されない。
- 共通の制限: ウェイクアップ後は約10秒で処理を終える必要がある。長時間実行するとシステムに抑制・終了されうる。
- 状態復元(State Restoration): `CBCentralManagerOptionRestoreIdentifierKey`/`CBPeripheralManagerOptionRestoreIdentifierKey`を指定することで、スキャン対象・接続中の機器・購読中の特性等を復元できる。

**未確認**: このアーカイブページはiOS 7世代の記述であり、現行iOSでも同じ制限が適用されるかは現行ドキュメントで再確認していない。

## NEHotspotConfiguration(機体がアクセスポイントになる構成)

出典: Apple Developer Documentation([NEHotspotConfiguration](https://developer.apple.com/documentation/networkextension/nehotspotconfiguration))、Apple Developer Forumsのスレッド。

- `init(ssid:passphrase:isWEP:)`でWEP/WPA/WPA2 personalのネットワークに参加できる(パスフレーズ8〜63文字)。
- 利用には Xcode で「Hotspot Configuration」capability の有効化が必要。DTSエンジニアの回答では、この capability 自体に Apple の個別承認は不要とされている(フォーラム回答であり公式文書での明記は未確認)。
- 接続後の疎通には`NWConnection`や`URLSession`の`waitsForConnectivity`など、接続性を待つAPIの利用をAppleが推奨している。
- **未確認**: 実際のユーザー操作フロー(確認ダイアログの有無・文言)は現行iOSで実機確認していない。

## Local Network Privacy(同一LAN探索)

出典: Apple [TN3179: Understanding local network privacy](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy)。

- ローカルネットワークへのアクセスには`NSLocalNetworkUsageDescription`の追加が必要(iOS 14以降)。
- Bonjourを使う場合は`NSBonjourServices`で使用するサービスタイプの宣言も必要、という開発者フォーラムの報告がある(未確認、TN3179内の該当箇所は直接確認できていない)。
- 同一サブネット限定かどうかの明記は見つかっていない(**未確認**)。

## バックグラウンドでのWi-Fiソケット通信

出典: Apple Developer Forums(DTSエンジニアの回答)、[TN2277](https://developer.apple.com/library/prerelease/mac/technotes/tn2277/_index.html)(旧版技術ノート)。

- アプリがサスペンドされていなければバックグラウンドでもTCP接続を維持できる、とDTSが回答している。問題はバックグラウンドかどうかではなく、サスペンドされるかどうか。
- サスペンド中はアプリのプロセスが一切実行されないため、受信データを処理できない(TN2277)。
- 音声ストリーミング等、サスペンドされない種類のアプリは継続できる。
- **未確認**: 現行iOSの正式な背景実行制限ドキュメント("iOS Background Execution Limits")そのものは未読。

## MultipeerConnectivityの相互接続性

出典: Apple Developer Forumsの複数スレッド。

- Multipeerの通信プロトコルは文書化されておらず、Apple製品間専用という開発者フォーラムでの回答がある。
- AppleのPeer-to-Peer Wi-FiはWi-Fi Directと互換性がない。
- Bonjourのみ、IETF RFCで定義されているため非Apple機器(Linux含む)でも相互運用できる。

## BLE/Wi-Fiの性能特性

出典: 複数の二次資料(Digi-Key、Sensorsジャーナル、Makezine)。**Bluetooth SIG公式仕様・IEEE 802.11規格そのものは未確認**。

- BLE: 最大2Mbit/s、到達距離約50m、Bluetooth Classicの約1/10の消費電力、という記述がある(出典により数値が異なる)。
- Wi-Fi: 大容量・高速だが消費電力は大きい。Wi-Fi 5で理論最大3.5Gbit/s、屋内最大100mという記述がある。
- 範囲・帯域・消費電力はトレードオフの関係にあり、同時に最大化できないという指摘が複数資料で一致している。

## Rust/Linux側のライブラリ

出典: [bluer](https://docs.rs/bluer/latest/bluer/)・[btleplug](https://docs.rs/btleplug/latest/btleplug/)・[webrtc](https://docs.rs/crate/webrtc/latest)・[str0m](https://docs.rs/str0m)のdocs.rsページ。

- `bluer`(v0.17.4時点): BlueZの公式Rustインターフェースを自称。GATTサーバ(peripheral)の公開・アドバタイズをサポート。安定性の明記は確認できていない。
- `btleplug`(v0.13.5時点): central専用と自称。peripheral/GATTサーバのサポートは記載なし。
- `webrtc-rs`: 開発元が「early stage」「新しいSans-IOアーキテクチャへ移行中」と明記。
- `str0m`: Sans I/O設計。開発元はサーバ(SFU)用途中心で検証しており、ピアツーピア(ICE)経路のテストは薄いと自認。

## BLEの相互認証(ペアリング/ボンディング)の発火条件

出典: 開発者フォーラム・OSSプロジェクトのIssue(いずれも非公式)。

- Core Bluetoothにはペアリングを明示的に開始するAPIがなく、暗号化が要求される特性への実際のアクセス時にOSが暗黙的にペアリングを行う、という報告がある。
- **未確認**: Apple公式ドキュメントでの正確な発火条件の記述は見つけられなかった。

[技術調査本体に戻る](drone-phone-comms-survey.md)
