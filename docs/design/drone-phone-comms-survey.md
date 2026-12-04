# スマートフォン-ドローン間通信方式の技術調査

【案】本文書は技術調査であり、技術選定・実装方針を確定しない。[ADR 0042](../adr/0042-robot-remote-command-authorization-gateway.md)が決めた「クラウドAPI経由・直接接続の両対応」というMUST要件を実現するための、制約と実現可能性の調査結果を記録する。

対象はiPhone(iOS)とLinux搭載機器(ラズパイ相当)の間の通信。公式資料を優先し、技術的に可能なことと実際に検証済みのことを区別する。実機検証はまだ行っていない。
**2026-12-04の再レビューを受け、調査漏れ(Wi-Fi Aware・AccessorySetupKit)の追加、通信層とアプリ認可層の混同の解消、「オフライン」を単一軸にしていた問題の修正、公式資料の読み込み不足の補強を行った。** 調査方法自体の改善点は[調査方法の振り返り](#調査方法の振り返り2026-12-04)に記録する。

調査の裏付け・出典の詳細は[参考資料](drone-phone-comms-survey-references.md)、実験計画は[実験計画](drone-phone-comms-survey-experiments.md)を参照する。

## 「オフライン」は単一の軸ではない(訂正)

前回版は「オフライン動作 可/不可」という1列で表現したが、これは少なくとも4つの独立した軸を混同していた。

| 軸 | 内容 |
| --- | --- |
| インターネット到達性 | 家庭のルーターがISP回線に接続できているか |
| クラウド(AWS)到達性 | インターネットがあっても、クラウドAPI自体に到達できるか(別軸) |
| 外部アクセスポイント依存 | 通信の成立に家庭用ルーター等の外部APが要るか |
| ローカル疎通 | スマホと機体が物理的に通信できる状態か(BLE到達範囲内、同一Wi-Fiネットワーク上等) |

同一LAN経由の通信は、**外部APは不要にできない**(ルーター自体は要る)。一方で**インターネット・クラウド到達性は不要**である。ルーターがローカルのDHCP/DNS/マルチキャストを提供できれば、ISP回線が切れていても同一LAN内の通信は継続しうる。機体AP方式は外部APへの依存すらない。クライアント分離(AP利用者間の通信を遮断する設定)が有効なルーター・機体APでは、同一LANでも疎通しない場合がある(未確認、実験項目とする)。

## 通信方式の比較(未検証、机上調査のみ)

| 方式 | 外部AP依存 | クラウド到達性 | iOS側API | 備考 |
| --- | --- | --- | --- | --- |
| BLE(iPhoneがcentral、機体がperipheral) | 不要 | 不要 | Core Bluetooth(`CBCentralManager`) | 機体側はLinuxのBlueZをGATTサーバとして使う想定。帯域は小さい |
| Wi-Fi・同一LAN(家庭のルーター等を介する) | 必要(ルーター) | 不要(ISP断でもLAN内疎通は継続しうる) | `Network.framework`(`NWConnection`)、Bonjour探索にはLocal Network Privacyの許可が要る | 家庭内利用の既定経路として有力 |
| Wi-Fi・機体がアクセスポイントになる構成 | 不要 | 不要(AP参加中は別経路のクラウド到達性が失われる可能性、未確認) | `NEHotspotConfiguration`でSSID・パスフレーズを指定し参加 | 要ユーザー操作・権限(Hotspot Configuration capability) |
| **Wi-Fi Aware(iOS 26〜、Wi-Fi Allianceの標準規格ベース)** | 不要 | 不要 | `WiFiAware`フレームワーク、ペアリングは`AccessorySetupKit`等に委譲 | iPhone 12以降・iOS/iPadOS 26以降が対象。`com.apple.developer.wifi-aware`エンタイトルメントが要り、Apple側の承認フローが要るという情報源がある(**Apple公式文書では未確認**)。機体側(Linux SBC)がWi-Fi Aware(NAN)規格に対応したチップ・ドライバーを持つ必要があり、**Linux SBCでの実現可能性は未検証** |
| Apple独自のP2P(MultipeerConnectivity等) | 不要 | 不要 | `MultipeerConnectivity` | **Apple製品間専用**。Linux機体とは相互接続できない(下記参照)。採用候補から外す(MultipeerConnectivity固有の制約であり、P2P通信全般を除外する理由にはしない。Wi-Fi Awareは別候補として残す) |

この表の性能数値は書かない。性能の実測値は[実験計画](drone-phone-comms-survey-experiments.md)で確認する。

## 通信層の認証と、アプリ層の認可を区別する

[ADR 0042](../adr/0042-robot-remote-command-authorization-gateway.md)の「相互認証」は、複数の異なる層を指しうる。層ごとに何が保証され、何が保証されないかを区別する。

| 層 | 内容 | 本調査での扱い |
| --- | --- | --- |
| Pairing(ペアリング) | BLEで鍵交換を行う初回手続き | BLEの標準機能。方式(Just Works/Passkey Entry等)によりMITM耐性が異なる(未検証、[参考資料](drone-phone-comms-survey-references.md)) |
| Bonding(ボンディング) | ペアリングで得た鍵を保存し、以後の接続で再利用する | Core Bluetoothに明示的な開始APIはない(後述) |
| 暗号化 | 通信内容の暗号化(BLEのリンク層暗号化、Wi-FiのWPA2/3) | BLEはGATT特性ごとに`encrypt-*`系フラグで要求可能(BlueZの`org.bluez.GattCharacteristic1`、[参考資料(続き)](drone-phone-comms-survey-references-2.md))。Wi-Fiの共有パスフレーズ(WPA2 personal)は、同じネットワークの全端末が同じ鍵を使うため、**端末ごとの識別にはならない**(後述の「Wi-Fi共有パスフレーズの限界」参照) |
| 相手認証(機体がどの個体か) | 通信相手が偽の機体でないことの確認 | BLEのボンディング、Wi-FiならTLS等のアプリ層認証が必要(未設計) |
| 所有権(この機体は誰の持ち物か) | [ADR 0046](../adr/0046-robot-device-credential-lifecycle.md)改訂版が扱う「スマホと機体のペアリング・所有権」 | 本調査の対象外。別途ADRで設計する |
| 操作認可(この操作をしてよいか) | [ADR 0042](../adr/0042-robot-remote-command-authorization-gateway.md)のCommand Gatewayが扱う | 本調査の対象外。通信層の認証が成立した後の話 |

**Wi-Fi共有パスフレーズの限界**: WPA2/WPA3 personalは、同じネットワークに参加する全端末が同じパスフレーズ(から導出した鍵)を共有する。このため、Wi-Fi接続が成立したこと自体は「この特定のスマホが認可された端末である」ことの証明にならない。所有権・操作認可はアプリ層(通信の中身)で別途確認する必要がある。

**BLEペアリング/ボンディングの発火条件**: Core Bluetoothには明示的にペアリングを開始するAPIがない。暗号化が要求される特性(`encrypt-read`等)に実際にアクセスした時点でOSが暗黙的にペアリングを行う、という報告がある(開発者フォーラム・OSSのIssueベース、Apple公式ドキュメントでの明記は確認できていない)。

## iOS側の制約(公式資料ベース)

- **MultipeerConnectivityはApple機器専用**。Appleのフォーラム回答は、このフレームワークの通信プロトコルが文書化されておらず、Apple製品間でのみ動作するとしている。Linux機体との直接通信には使えない。
- **機体がWi-Fiアクセスポイントになる構成**は、iOS側で`NEHotspotConfiguration`を使い、SSID・パスフレーズを指定して参加させる(WPA/WPA2 personalはパスフレーズ8〜63文字)。Xcodeで「Hotspot Configuration」capabilityの有効化が必要。
  - **設定の成功と通信の成功は別(訂正)**: `apply(_:completionHandler:)`の完了ハンドラは「要求を受け付けた」時点で呼ばれる可能性があり、呼ばれた時点で実際にネットワークへ参加しIP到達性を得たことまでは保証しない、という開発者フォーラムでのApple DTS回答がある(未確認、[参考資料](drone-phone-comms-survey-references.md))。接続後にサービスへ到達するには`NWConnection`や`URLSession`の`waitsForConnectivity`のような、接続性を待つAPIを使うようAppleが案内している。
  - **`joinOnce`とバックグラウンド切断**: `joinOnce`を有効にした設定は、アプリがバックグラウンドに一定時間(複数の開発者報告で15秒という値が繰り返し言及されている。**Apple公式文書での明記は確認できていない**)入ると切断されるという報告が複数ある。永続的な設定(`joinOnce`を使わない)との挙動差、ユーザーが手動でネットワークを切り替えた場合の復帰方法は未確認。
  - **機体AP接続中のクラウド到達性**: iPhoneが単一のWi-Fi無線で機体のAPに接続している間、従来のインターネット経由のWi-Fiネットワークから切り離される可能性がある(セルラー回線があれば別経路で到達しうる)。公式文書での明記は確認できていない。
- **同一LAN探索(Bonjour)にはLocal Network Privacyの許可が要る**。iOS 14以降、`Info.plist`に`NSLocalNetworkUsageDescription`を追加し、ユーザーが許可しないとローカルネットワークへのアクセスが成立しない。特定のBonjourサービスを登録・探索する場合は`NSBonjourServices`にサービスタイプを列挙する必要がある(TN3179)。
- **バックグラウンドでの通信は大きく制限される**。Core BluetoothのBLE central/peripheralロールは`bluetooth-central`/`bluetooth-peripheral`のバックグラウンドモードを有効にすれば、接続の確立・特性の読み書き等の継続は可能。ただしスキャン間隔の低下、ローカル名のアドバタイズ省略など複数の制約がある(詳細は[参考資料](drone-phone-comms-survey-references.md))。**Wi-Fiソケット通信はアプリがサスペンドされると継続できない**。フォアグラウンド常駐が前提になる設計を想定する。
- **Bluetoothの状態復元・アプリ再起動の条件(iOS 26で変更の情報あり)**: ユーザーによるアプリの強制終了後、従来は状態復元によるアプリの再起動は行われなかった。iOS 26では`AccessorySetupKit`で設定したアクセサリに限り、強制終了後も再起動されるという情報源がある。**Apple公式のTN3115本文は本調査では直接確認できていない**(ページがJavaScript描画のため、本調査で使った取得手段では読めなかった。検索エンジンの要約・二次資料のみ)。OSによる終了(メモリ不足)・ユーザーの強制終了・端末の再起動は、それぞれ別の再起動保証を持つ可能性があり、無条件に同じ扱いをしない。
- **AccessorySetupKit(iOS 18〜)**: Bluetooth・Wi-Fiアクセサリの発見・初期設定・権限付与を1つのピッカーUIに統合するフレームワーク。WWDC24セッションの要約によれば、従来のBluetoothペアリングダイアログ・Wi-Fi参加確認・Bluetoothアクセサリペアリング確認の3つの権限を1つの操作に統合する。**通信プロトコルそのものではなく、発見・初期設定の手段**として本調査では区別する。MFi認証が必須かどうかは確認できていない。

## Linux/Rust側のライブラリ

- **`bluer`**(BlueZのRustバインディング、Linux専用): GATTサーバ(peripheral)役割を公式にサポートしている。特性の読み書き・通知、アドバタイズも可能。
  - **`bluer`は唯一の選択肢ではない(訂正)**: `btleplug`がcentral専用で使えないことと、`bluer`以外に手段がないことは別の話。D-Bus経由でBlueZを操作する他のRustクレート(`gattrs`・`rustable`・`bluebus`)も候補になりうる。ただし成熟度(APIの完成度・保守状況)は`bluer`ほど確認できていない。`org.bluez.GattManager1`等のD-Bus APIを直接実装する選択肢もある。
- **`btleplug`**: central役割専用。peripheral/GATTサーバの記述はなく、**本用途(機体側をGATTサーバにする)には使えない**。
- **機体のWi-Fiアクセスポイント化**は専用のRustクレートではなく、Linux側の`hostapd`・`NetworkManager`等のシステム設定で行う想定(未検証)。
- **将来の映像配信(WebRTC)**: `webrtc-rs`は開発元が「early stage」と明記し、新アーキテクチャへの移行途中。`str0m`はサーバ(SFU)用途での実績が中心で、ピアツーピア(ICE)経路の検証は薄いと自認している。どちらも初期リリースの必須要件にしない方針([業務シナリオ](../prd/schedule-robot-fleet-scenarios.md))と整合する。

## 性能の比較方法(訂正: 数値の混同を避ける)

前回版はBLE「最大2Mbit/s」・Wi-Fi「理論最大3.5Gbit/s」のような数値を並べたが、これらはPHY理論速度・実効スループット・距離・消費電力という異なる性質の値を区別せずに扱っていた。これらは出典・条件が確認できない限り採用根拠にしない。後続の実験で測定すべき指標を[実験計画](drone-phone-comms-survey-experiments.md)に分離して記録する。Bluetooth SIG公式仕様・IEEE 802.11規格そのものの確認はできていない([参考資料](drone-phone-comms-survey-references.md))。

## 技術的な制約一覧(まとめ)

- 「オフライン対応」は単一の尺度ではなく、インターネット・クラウド・外部AP依存・ローカル疎通の4軸で評価する。
- Wi-Fi経路はアプリがフォアグラウンドである必要が強く、BLEより背景実行の制約が厳しい。iOS 26以降は`AccessorySetupKit`経由のアクセサリに限り、強制終了後の再起動条件が変わるという情報があるが未確認。
- 通信層の認証(ペアリング・暗号化)と、所有権・操作認可は別の層であり、Wi-Fi共有パスフレーズだけでは端末の識別にならない。
- BLEは帯域が小さく、将来の映像配信には使えない(机上の想定、実測はしていない)。
- MultipeerConnectivityは不採用(Apple専用)。Wi-Fi Awareは新候補だが、機体側(Linux)のチップ・ドライバー対応状況が未検証。
- 機体側をGATTサーバにするには`btleplug`ではなく`bluer`等のBlueZ D-Bus系クレートが必要。`bluer`は候補の1つであり必須依存ではない。
- `NEHotspotConfiguration`は設定の成功と実際の通信確立を区別する必要がある。

## 調査方法の振り返り(2026-12-04)

2026-12-04の再レビューで、個別API名から検索する前に公式の全体像・API索引・技術ノートを辿ることの重要性を指摘された。本調査でも、多くのApple公式ページがJavaScriptで本文を描画しており、本調査で使った取得手段ではタイトルしか得られないという制約に直面した。該当箇所は検索エンジンの要約を二次資料として明記し、一次資料そのものの確認ができていない旨を区別して記載した。未確認事項は「何を調べようとしたか」「どこまでの情報源に当たったか」を[参考資料](drone-phone-comms-survey-references.md)に記録する。

[既知のギャップ](../architecture/known-gaps-schedule-robot.md)にも未検証事項を記録する。
