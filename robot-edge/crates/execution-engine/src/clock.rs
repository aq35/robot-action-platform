//! ADR 0044 の Clock ポートを Rust の trait として再解釈する。

use std::cell::Cell;

pub type Tick = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockReading {
    Known(Tick),
    /// 時刻の正本が不明な状態([ADR 0060](../../../docs/adr/0060-drone-state-authority.md)の通信軸・TR-02相当)。
    Unknown,
}

pub trait Clock {
    fn now(&self) -> ClockReading;
}

/// 実時間の sleep に依存しないテストのための、明示的に進める仮想時計。
pub struct VirtualClock {
    reading: Cell<ClockReading>,
}

impl VirtualClock {
    pub fn new(start: Tick) -> Self {
        Self {
            reading: Cell::new(ClockReading::Known(start)),
        }
    }

    pub fn set(&self, reading: ClockReading) {
        self.reading.set(reading);
    }

    pub fn advance_to(&self, tick: Tick) {
        self.reading.set(ClockReading::Known(tick));
    }
}

impl Clock for VirtualClock {
    fn now(&self) -> ClockReading {
        self.reading.get()
    }
}
