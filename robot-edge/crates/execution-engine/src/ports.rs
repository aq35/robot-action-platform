//! [ADR 0044](../../../docs/adr/0044-testability-clock-and-io-ports.md)のポート方針を、
//! 独立した飛行制御層([ADR 0054](../../../docs/adr/0054-robot-edge-failsafe-and-deadman-switch.md))向けに
//! Rustのtraitとして再解釈する。本クレートはこのtraitの実装を持たない。模擬飛行制御はテスト側(tests/support)にある。

use crate::domain::Action;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ActionHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionOutcome {
    Pending,
    Succeeded,
    Failed,
    /// 要求受付後、結果を確認できない状態([ADR 0061](../../../docs/adr/0061-drone-execution-contract.md) EX-02/EX-03)。
    /// このポートの利用側は、この値を理由に自動で再送してはならない。
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterruptOutcome {
    Confirmed,
    NotConfirmed,
    Unknown,
}

/// 実機の「独立した飛行制御」層への要求と観測を分離したポート。
/// 安全側動作そのものはこのポートの外([ADR 0054](../../../docs/adr/0054-robot-edge-failsafe-and-deadman-switch.md))にある。
pub trait FlightControlPort {
    /// 行動の実行をこの層に要求する。要求の受付自体は物理動作の完了を意味しない。
    fn begin_action(&mut self, action: &Action) -> ActionHandle;

    /// 直近の要求の観測結果を取得する。要求受付と観測結果を同じ呼び出しに混ぜない。
    fn poll_action(&mut self, handle: ActionHandle) -> ActionOutcome;

    /// 実行中の行動の中断を要求し、中断が確認されたかどうかを返す。
    /// 確認されない場合、呼び出し側は新しい行動を開始してはならない。
    fn request_interrupt(&mut self, handle: ActionHandle) -> InterruptOutcome;
}
