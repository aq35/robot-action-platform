# 実験計画(スマートフォン-ドローン間通信調査)

[技術調査本体](drone-phone-comms-survey.md)のうち、机上調査だけでは判断できない項目と、それを確認するための実験・機材候補をまとめる。いずれも未実施。

## 未検証事項一覧

- BLE central↔peripheral(iPhone↔Linux機体)間の実効帯域・遅延・切断復帰時間。
- `bluer`でのGATTサーバ実装が、iOSのCore Bluetooth central実装と実際に接続・読み書き・通知できるか。
- `NEHotspotConfiguration`での機体AP接続の実際のユーザー操作フロー(確認ダイアログの有無・頻度)。
- バックグラウンド状態(ロック画面・他アプリ使用中)でのBLE接続維持の実際の挙動(iOSバージョンごとの差異を含む)。
- 同一LAN(家庭用ルーター)経由でのBonjour探索の到達範囲(サブネットをまたぐ場合の挙動含む)。
- BLEペアリング/ボンディングの実際の発火タイミングとユーザー体験(確認ダイアログの文言・回数)。
- クラウドAPI経由と直接接続を同一アプリ内でどう切り替えるか(経路の検出・フォールバックの実装パターン)。
- BLE/Wi-Fiそれぞれの消費電力の実測値(機体バッテリーへの影響)。

## 実機が不要(シミュレータ・机上で確認できる項目)

- `bluer`のAPI仕様の読み込み・サンプルコードのビルド確認。
- iOSシミュレータでのCore Bluetooth central実装の雛形作成(ただしiOSシミュレータはBLEハードウェアに非対応のため、実際の通信確認はできない=この時点で机上の限界に達する)。
- `NEHotspotConfiguration`のAPI呼び出しコードのビルド確認(実際のネットワーク参加はシミュレータでは検証不可)。

## 実機が必要な項目

- BLEの実効帯域・遅延・消費電力の実測。
- `NEHotspotConfiguration`での機体AP参加フロー全体(実際のiPhone実機+Wi-Fi AP化したLinux機器)。
- バックグラウンド遷移時の接続維持・復帰挙動。
- ペアリング/ボンディングの実際の発火と再接続時の挙動。

## 候補となる機材・ソフトウェア

- iPhone実機1台以上(異なるiOSバージョンでの挙動差を見るため、可能であれば2台以上)。
- Linux搭載SBC(ラズパイ等、BlueZが動作しBLEアダプタを持つもの)。
- `bluer`クレートでのGATTサーバ試作コード一式。
- Wi-Fi AP化のための`hostapd`または`NetworkManager`の設定一式。
- 消費電力測定用のUSB電流計(SBC側)、iOS側はXcodeのEnergy Log/Instruments。
- Wi-Fiルーター(同一LAN経路の検証用、家庭用ルーター相当)。

## この実験計画の位置づけ

本調査・実験計画は技術調査段階であり、アーキテクチャ・実装方針の確定ではない。実験結果は別のPRで[技術調査本体](drone-phone-comms-survey.md)・関連ADR([ADR 0042](../adr/0042-robot-remote-command-authorization-gateway.md)等)に反映する。

[技術調査本体に戻る](drone-phone-comms-survey.md)
