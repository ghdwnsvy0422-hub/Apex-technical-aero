use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

pub enum Word {
    Share(f32),
    Ready,
    Trouble(String),
}

pub fn watch() -> Option<Receiver<Word>> {
    None
}

pub fn folder() -> Option<PathBuf> {
    None
}

pub fn settle(_: &Path) {}

pub fn again() -> Result<(), String> {
    Err("브라우저에서는 새로 고치면 새 버전이 됩니다".into())
}
