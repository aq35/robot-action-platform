//! [ADR 0044](../../../docs/adr/0044-testability-clock-and-io-ports.md)のポート方針を永続化に適用する。
//! [検証計画](../../../docs/architecture/drone-execution-verification.md)の原則に従い、
//! 再起動耐性の検証は`MemoryStore`ではなく`FileStore`(実際の永続化実装)を使う。

use crate::domain::StoreState;
use std::fs;
use std::io;
use std::path::PathBuf;

#[derive(Debug)]
pub enum PersistError {
    Io(io::Error),
    Serde(serde_json::Error),
}

impl From<io::Error> for PersistError {
    fn from(e: io::Error) -> Self {
        PersistError::Io(e)
    }
}

impl From<serde_json::Error> for PersistError {
    fn from(e: serde_json::Error) -> Self {
        PersistError::Serde(e)
    }
}

pub trait PersistencePort {
    /// 起動時に一度呼ばれる。保存されたデータが存在しない場合のみ空の状態を返す。
    /// 存在するが読み込み・復号に失敗した場合は空の状態へ化けさせず、エラーを返す
    /// (レビュー指摘: 破損したデータを新規受付可能な空状態と区別する)。
    fn load(&self) -> Result<StoreState, PersistError>;
    fn save(&mut self, state: &StoreState) -> Result<(), PersistError>;
}

/// プロセス内のみで保持する永続化。再起動を跨がないテストで使う。
/// `load`は常に空の状態を返すため、再起動耐性の検証には使えない
/// (検証計画の「インメモリの代替だけで再起動耐性を合格としない」に従う)。
#[derive(Default)]
pub struct MemoryStore;

impl PersistencePort for MemoryStore {
    fn load(&self) -> Result<StoreState, PersistError> {
        Ok(StoreState::default())
    }

    fn save(&mut self, _state: &StoreState) -> Result<(), PersistError> {
        Ok(())
    }
}

/// ファイルに書き出す永続化。一時ファイルへ書いてからrenameすることで、
/// 書き込み途中のファイルを正本として読まないようにする。
/// fsyncは行わない(OSのページキャッシュ障害までは模擬しない。既知の限界として記録する)。
pub struct FileStore {
    path: PathBuf,
}

impl FileStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }
}

impl PersistencePort for FileStore {
    fn load(&self) -> Result<StoreState, PersistError> {
        match fs::read(&self.path) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(StoreState::default()),
            Err(e) => Err(PersistError::Io(e)),
        }
    }

    fn save(&mut self, state: &StoreState) -> Result<(), PersistError> {
        let bytes = serde_json::to_vec_pretty(state)?;
        let tmp = self.path.with_extension("tmp");
        fs::write(&tmp, &bytes)?;
        fs::rename(&tmp, &self.path)?;
        Ok(())
    }
}
