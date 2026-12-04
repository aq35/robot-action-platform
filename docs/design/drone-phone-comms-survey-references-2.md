# 参考資料・出典(続き、2026-12-04の再調査分)

[参考資料](drone-phone-comms-survey-references.md)から分離した(本文書の目安行数を超えたため)。1回目のレビュー対応で調査した項目をまとめる。

## Wi-Fi Aware(新規追加、iOS 26〜)

出典: [Apple Wi-Fi Awareドキュメント](https://developer.apple.com/documentation/wifiaware)(本文未取得、タイトルのみ)、検索エンジンの要約(GitHub上のラッパー実装の説明、Espressifの技術ブログ等)。**一次資料未確認**。

- iPhone 12以降、iOS/iPadOS 26以降が対象、という要約がある。
- `com.apple.developer.wifi-aware`エンタイトルメントが必要で、Publish/Subscribeのロールを持つ。アプリの`Info.plist`で`WiFiAwareServices`にサービスを宣言する。
- エンタイトルメント自体の取得に、Appleへの個別申請・承認フローが要るという情報源があるが、**Apple公式ドキュメントでの確認はできていない**。
- ペアリングは`AccessorySetupKit`または`DeviceDiscoveryUI`に委ねられ、ペアリング後にWi-Fi Aware/Network frameworkで接続を開く、という構成が示唆されている。
- Apple側のドキュメントは「Wi-Fi Aware認証済みアクセサリ」を前提にした書きぶりで、Linux SBC等の自作ハードウェアでの利用可否には触れていない(確認した範囲では言及なし)。
- Wi-Fi Alliance策定のWi-Fi Aware(NAN)規格がベースと推測されるが、Appleの実装がどこまで標準準拠かは未確認。機体側がこの規格に対応する無線チップ・Linuxドライバーを持つ必要があり、**ラズパイ等のLinux SBCでの実現可能性は完全に未検証**。

## AccessorySetupKit(新規追加)

出典: [WWDC24セッション「Meet AccessorySetupKit」](https://developer.apple.com/videos/play/wwdc2024/10203/)の検索エンジン要約。**セッション動画・文字起こし本体は未確認**。

- Bluetooth・Wi-Fiアクセサリの発見・初期設定・権限付与を1つのピッカーUIに統合する。
- 「Bluetoothペアリングダイアログ・Wi-Fi参加確認・Bluetoothアクセサリペアリング確認という従来別々だった3つの権限を1つの操作に統合する」という要約がある。
- 発見ルールはBluetoothサービス・Wi-Fi SSID・ベンダー識別子等でマッチングできる、という要約がある。
- Wi-Fiネットワークへの参加自体は別途`NEHotspotConfiguration`等のリクエストが必要、という要約がある(AccessorySetupKitは発見・初期設定のみ)。
- MFi認証が必須かどうかは、検索した範囲の資料では明記を見つけられなかった(**未確認**)。

## Bluetooth状態復元とアプリ再起動の条件(TN3115)

出典: [TN3115](https://developer.apple.com/documentation/technotes/tn3115-bluetooth-state-restoration-app-relaunch-rules)(本文未取得、タイトルのみ)、旧版の[QA1962](https://developer.apple.com/library/archive/qa/qa1962/_index.html)、検索エンジンの要約・GitHub上の二次資料。**TN3115本文は未確認**。

- 旧版QA1962の要約では、ユーザーによるアプリの強制終了後は状態復元によるアプリの再起動が行われない、とされる。
- 検索結果の中に、TN3115を引用するとされる資料として「iOS 26以降は、`AccessorySetupKit`でセットアップしたアクセサリに限り、ユーザーの強制終了後もアプリが再起動される」という記述があるが、これは二次資料からの孫引きであり、TN3115本文・公式記述の直接確認はできていない。
- 端末の再起動時の扱いについて、情報源間で記述が一致しない(再起動後は初回アンロック後にBluetoothイベントで再起動できる、とする資料と、再起動は復元の失敗要因とする資料の両方がある)。**矛盾しており未確認のまま残す**。
- OSによる終了(メモリ不足等)・ユーザーの強制終了・端末の再起動は、区別して扱われる可能性があるが、3者の違いを明確に記述した一次資料は確認できていない。

## BLE GATT特性の暗号化フラグ(BlueZ)

出典: [BlueZ `org.bluez.GattCharacteristic1` D-Bus API仕様](https://github.com/bluez/bluez/blob/master/doc/org.bluez.GattCharacteristic.rst)(2023年10月付、直接確認済み)。

- `Flags`プロパティに指定できる暗号化・認証関連の値: `encrypt-read`・`encrypt-write`・`encrypt-notify`(サーバのみ)・`encrypt-indicate`(サーバのみ)・`encrypt-authenticated-read`・`encrypt-authenticated-write`・`encrypt-authenticated-notify`(サーバのみ)・`encrypt-authenticated-indicate`(サーバのみ)・`secure-read`/`secure-write`/`secure-notify`/`secure-indicate`(いずれもサーバのみ)・`authenticated-signed-writes`・`authorize`。
- これらのフラグの詳細な意味は、Bluetooth Core仕様の「Table 3.5: Characteristic Properties bit field」「Table 3.8: Characteristic Extended Properties bit field」を参照するよう仕様書自身が指示している。**Core仕様そのものは本調査で確認していない**。
- `ReadValue`/`WriteValue`は`org.bluez.Error.NotPermitted`・`org.bluez.Error.NotAuthorized`を返しうる、という記述がある。

## Linux/Rust側のGATTサーバ代替ライブラリ

出典: docs.rsの各クレートページ(検索エンジン経由の要約)。

- `gattrs`: `zbus`ベースのGATTサーバ実装。マクロでサービス・特性を宣言する薄いラッパー、という紹介がある。
- `rustable`: ローカルGATTサーバ機能(サービス作成、特性の読み書き)をサポートするが、READMEにサーバ側のディスクリプタ対応が「To Do」と明記されているという情報があり、成熟度は未確認。
- `bluebus`: `zbus`ベースで`org.bluez`のGATTヘルパーを提供する。
- `bluez-async`: central(クライアント)役割専用であり、GATTサーバ用途には使えない。
- `org.bluez.GattManager1`等のD-Bus APIを直接実装する選択肢もあるが、既存クレートでこれを行う実装は確認した範囲では見つからなかった。

## ネットワークAPI選定のガイダンス(TN3151)

出典: [TN3151: Choosing the right networking API](https://developer.apple.com/documentation/technotes/tn3151-choosing-the-right-networking-api)(本文はJavaScript描画のため未取得)。**未確認のまま残す**。ローカルアクセサリ通信における`Network.framework`/`URLSession`/BSDソケットの使い分けの推奨は、本調査では確認できていない。別途ブラウザでの直接確認が必要。

[参考資料に戻る](drone-phone-comms-survey-references.md)
