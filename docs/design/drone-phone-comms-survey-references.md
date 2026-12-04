# 参考資料・出典(スマートフォン-ドローン間通信調査)

[技術調査本体](drone-phone-comms-survey.md)の根拠一覧。公式資料からの引用・要約と、未確認事項を区別する。

## 本調査の限界(2026-12-04追記)

本調査で使った取得手段は、多くのApple公式ドキュメントページ(`developer.apple.com/documentation/...`)がJavaScriptで本文を描画するため、ページタイトルしか取得できなかった。該当箇所は、Web検索で得られる要約・引用(検索エンジンが保持するキャッシュ・スニペット経由)を二次的な根拠として使い、**一次資料そのものを直接確認できていない**ことを明記する。確認日・検索語は各項目に記録する。実際の一次資料確認(ブラウザでの閲覧等)は別途行う必要がある。

## Core Bluetoothのバックグラウンド動作

出典: Appleの旧版ドキュメント(2013年更新のアーカイブページ、現行の[Core Bluetooth](https://developer.apple.com/documentation/corebluetooth/)ページでの再確認はできていない)。

- `bluetooth-central`モード: バックグラウンドでも周辺機器の発見・接続・特性の読み書きは可能。ただし`CBCentralManagerScanOptionAllowDuplicatesKey`は無視され、複数の発見イベントが1つにまとめられる。全アプリがバックグラウンドの場合、スキャン間隔が伸びる。
- `bluetooth-peripheral`モード: バックグラウンドでも読み書き・購読イベントの処理、アドバタイズの継続が可能。ただしローカル名(`CBAdvertisementDataLocalNameKey`)は無視され、サービスUUIDは「オーバーフロー領域」に置かれ、明示的にスキャンしている端末からしか発見されない。
- 共通の制限: ウェイクアップ後は約10秒で処理を終える必要がある。長時間実行するとシステムに抑制・終了されうる。
- 状態復元(State Restoration): `CBCentralManagerOptionRestoreIdentifierKey`/`CBPeripheralManagerOptionRestoreIdentifierKey`を指定することで、スキャン対象・接続中の機器・購読中の特性等を復元できる。

**未確認**: このアーカイブページはiOS 7世代の記述であり、現行iOSでも同じ制限が適用されるかは現行ドキュメントで再確認していない。

## NEHotspotConfiguration(機体がアクセスポイントになる構成)

出典: Apple Developer Documentation([NEHotspotConfiguration](https://developer.apple.com/documentation/networkextension/nehotspotconfiguration)、[apply(_:completionHandler:)](https://developer.apple.com/documentation/networkextension/nehotspotconfigurationmanager/apply(_:completionhandler:))、[joinOnce](https://developer.apple.com/documentation/networkextension/nehotspotconfiguration/joinonce)、いずれもページ本文はJavaScript描画のため未取得)、Apple Developer Forumsの複数スレッド(二次資料)。

- `init(ssid:passphrase:isWEP:)`でWEP/WPA/WPA2 personalのネットワークに参加できる(パスフレーズ8〜63文字)。
- 利用には Xcode で「Hotspot Configuration」capability の有効化が必要。DTSエンジニアの回答では、この capability 自体に Apple の個別承認は不要とされている(フォーラム回答であり公式文書での明記は未確認)。
- **設定の成功と通信の成功は別**: Apple DTSが帰属するとされるフォーラム投稿([スレッド例](https://developer.apple.com/forums/thread/719422))は、完了ハンドラが要求を受け付けた時点で呼ばれる可能性があり、実際の参加・疎通を保証しないと述べている、という検索エンジンの要約がある。**一次資料(該当フォーラムページ本文)は未確認**。
- **`joinOnce`とバックグラウンド15秒切断**: 複数のブログ・フォーラム投稿([例](https://www.faqcode4u.com/faq/112508/ipados-network-connected-via-nehotspotconfiguration-disconnects-after-a-while)、[例](https://developer.apple.com/forums/thread/700612))は、`joinOnce=true`の設定だとアプリがバックグラウンドに15秒程度入ると切断される、と報告している。**この具体的な秒数はApple公式ドキュメントで確認できていない**。開発者間でも挙動の報告が割れている(iOS 13.4betaで改善されたという報告と改善されていないという報告の両方がある)。現行iOSでの挙動は未確認。
- 接続後の疎通には`NWConnection`や`URLSession`の`waitsForConnectivity`など、接続性を待つAPIの利用をAppleが推奨している。
- **未確認**: 実際のユーザー操作フロー(確認ダイアログの有無・文言)、機体AP接続中のクラウド(インターネット)到達性の扱いは現行iOSで実機確認していない。

## Local Network Privacy(同一LAN探索)

出典: Apple [TN3179: Understanding local network privacy](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy)(本文はJavaScript描画のため未取得、検索エンジンの要約を使用)、関連する[`NSBonjourServices`のプロパティリストキー解説ページ](https://developer.apple.com/documentation/bundleresources/information-property-list/nsbonjourservices)。

- ローカルネットワークへのアクセスには`NSLocalNetworkUsageDescription`の追加が必要(iOS 14以降)。
- 特定のBonjourサービスを登録・探索する場合は、`NSBonjourServices`にサービスタイプを列挙する必要がある、という記述が検索結果の要約にある(「アプリがローカルネットワーク上の特定のBonjourサービスを登録・探索する場合は、NSBonjourServicesプロパティにサービスタイプの一覧を追加する」)。TN3179本文の直接確認はできていない。
- 開発者コメントの中に、iOS 18.1で`NSLocalNetworkUsageDescription`が必須化したという報告があるが、これは単一の開発者の経験談であり確認できていない。
- 同一サブネット限定かどうかの明記は見つかっていない(**未確認**)。

## バックグラウンドでのWi-Fiソケット通信

出典: Apple Developer Forums(DTSエンジニアの回答)、[TN2277](https://developer.apple.com/library/prerelease/mac/technotes/tn2277/_index.html)(旧版技術ノート)。

- アプリがサスペンドされていなければバックグラウンドでもTCP接続を維持できる、とDTSが回答している。問題はバックグラウンドかどうかではなく、サスペンドされるかどうか。
- サスペンド中はアプリのプロセスが一切実行されないため、受信データを処理できない(TN2277)。
- 音声ストリーミング等、サスペンドされない種類のアプリは継続できる。
- **未確認**: 現行iOSの正式な背景実行制限ドキュメント("iOS Background Execution Limits")そのものは未読。

Wi-Fi Aware・AccessorySetupKit・Bluetooth状態復元(TN3115)・BLE GATT暗号化フラグ・Rust側のGATTサーバ代替ライブラリは[参考資料(続き)](drone-phone-comms-survey-references-2.md)に分離した(本文書の目安行数を超えたため)。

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

出典: [bluer](https://docs.rs/bluer/latest/bluer/)・[btleplug](https://docs.rs/btleplug/latest/btleplug/)・[webrtc](https://docs.rs/crate/webrtc/latest)・[str0m](https://docs.rs/str0m)のdocs.rsページ。GATTサーバの代替ライブラリ(`gattrs`等)は[参考資料(続き)](drone-phone-comms-survey-references-2.md)参照。

- `bluer`(v0.17.4時点): BlueZの公式Rustインターフェースを自称。内部で`dbus`クレート(dbus-rs)を使用。GATTサーバ(peripheral)の公開・アドバタイズをサポート。安定性の明記は確認できていない。
- `btleplug`(v0.13.5時点): central専用と自称。peripheral/GATTサーバのサポートは記載なし。
- `webrtc-rs`: 開発元が「early stage」「新しいSans-IOアーキテクチャへ移行中」と明記。
- `str0m`: Sans I/O設計。開発元はサーバ(SFU)用途中心で検証しており、ピアツーピア(ICE)経路のテストは薄いと自認。

ネットワークAPI選定のガイダンス(TN3151)は[参考資料(続き)](drone-phone-comms-survey-references-2.md)参照。

## BLEの相互認証(ペアリング/ボンディング)の発火条件

出典: 開発者フォーラム・OSSプロジェクトのIssue(いずれも非公式)。

- Core Bluetoothにはペアリングを明示的に開始するAPIがなく、暗号化が要求される特性への実際のアクセス時にOSが暗黙的にペアリングを行う、という報告がある。
- **未確認**: Apple公式ドキュメントでの正確な発火条件の記述は見つけられなかった。

[技術調査本体に戻る](drone-phone-comms-survey.md)
