//! テスト専用の模擬飛行制御(`FlightControlPort`の実装)。
//! 裁定ロジック(優先度・重複排除・永続化境界)はここに置かない。すべて`execution_engine`クレート側にある。
//! ここは「要求受付と観測結果を別に返す」「許可拒否・応答消失・結果不明を注入できる」ことだけを担う。
//!
//! Rustの結合テストは`tests/`内のファイルごとに別バイナリとしてこのモジュールを個別にコンパイルするため、
//! このモジュールが提供する機能のうち、特定の1ファイルだけが使う項目は他のバイナリでは未使用警告になる。
//! これは共有テストヘルパーの既知の制約であり、本体クレート側の未使用コードではないため許容する。
#![allow(dead_code)]

use execution_engine::{
    Action, ActionHandle, ActionOutcome, FlightControlPort, InterruptOutcome, PersistError,
    PersistencePort, StoreState,
};
use std::collections::{HashMap, VecDeque};

#[derive(Clone, Debug)]
pub enum Script {
    /// `n`回目のpollで成功を返す。それまではPending。
    SucceedAfter(u32),
    Fail,
    Unknown,
}

pub struct SimFlightControl {
    next_handle: u64,
    poll_counts: HashMap<u64, u32>,
    script: Script,
    interrupt_outcomes: VecDeque<InterruptOutcome>,
    pub begin_calls: Vec<Action>,
    pub poll_call_count: u32,
}

impl SimFlightControl {
    pub fn new(script: Script) -> Self {
        Self {
            next_handle: 0,
            poll_counts: HashMap::new(),
            script,
            interrupt_outcomes: VecDeque::new(),
            begin_calls: Vec::new(),
            poll_call_count: 0,
        }
    }

    /// 次回以降の`request_interrupt`が返す値を予約する(未予約時はConfirmed)。
    pub fn queue_interrupt_outcome(&mut self, outcome: InterruptOutcome) {
        self.interrupt_outcomes.push_back(outcome);
    }
}

impl FlightControlPort for SimFlightControl {
    fn begin_action(&mut self, action: &Action) -> ActionHandle {
        self.begin_calls.push(action.clone());
        let handle = self.next_handle;
        self.next_handle += 1;
        self.poll_counts.insert(handle, 0);
        ActionHandle(handle)
    }

    fn poll_action(&mut self, handle: ActionHandle) -> ActionOutcome {
        self.poll_call_count += 1;
        let count = self.poll_counts.entry(handle.0).or_insert(0);
        *count += 1;
        match &self.script {
            Script::SucceedAfter(n) => {
                if *count >= *n {
                    ActionOutcome::Succeeded
                } else {
                    ActionOutcome::Pending
                }
            }
            Script::Fail => ActionOutcome::Failed,
            Script::Unknown => ActionOutcome::Unknown,
        }
    }

    fn request_interrupt(&mut self, _handle: ActionHandle) -> InterruptOutcome {
        self.interrupt_outcomes
            .pop_front()
            .unwrap_or(InterruptOutcome::Confirmed)
    }
}

/// `save`がN回目の呼び出しだけ(1始まり)失敗する永続化ポート。
/// それ以外の呼び出しは実際に状態を保持する(`MemoryStore`相当の挙動)。
/// P1-1/EX-06: 保存失敗時に外部要求(begin_action)が発生していないことを確認するために使う。
pub struct FailingStore {
    state: StoreState,
    call_count: u32,
    fail_on_call: u32,
}

impl FailingStore {
    pub fn fail_on_nth_save(fail_on_call: u32) -> Self {
        Self {
            state: StoreState::default(),
            call_count: 0,
            fail_on_call,
        }
    }
}

impl PersistencePort for FailingStore {
    fn load(&self) -> Result<StoreState, PersistError> {
        Ok(self.state.clone())
    }

    fn save(&mut self, state: &StoreState) -> Result<(), PersistError> {
        self.call_count += 1;
        if self.call_count == self.fail_on_call {
            return Err(PersistError::Io(std::io::Error::other(
                "模擬した保存失敗(テスト専用)",
            )));
        }
        self.state = state.clone();
        Ok(())
    }
}

pub fn one_shot_action() -> Action {
    Action::Speak {
        text_code: "GREETING_01".to_string(),
    }
}

pub fn navigate(destination: &str) -> Action {
    Action::Navigate {
        destination: destination.to_string(),
    }
}
