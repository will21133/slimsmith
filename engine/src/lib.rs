//! Finds what AI coding tools keep on the disk and shrinks old chats without losing a byte.
//!
//! Most of a chat file is screenshots, written as text and often twice. Each picture is kept once, as the
//! picture it was, in the picture folder; a tiny picture that names it takes its place. The file keeps its
//! length (blanks fill the gap), so programs that remember positions in it still find them. Then the system
//! compresses the file in a way that programs reading it do not notice.
pub mod app;
pub mod chats;
pub mod compress;
pub mod copies;
pub mod extras;
pub mod mcp;
pub mod media;
pub mod places;
pub mod slim;
pub mod store;
pub mod works;

/// What went wrong, in both languages of the interface
#[derive(Debug, Clone, serde::Serialize)]
pub struct Problem { pub en: String, pub zh: String }
impl Problem {
    pub fn new(en: impl Into<String>, zh: impl Into<String>) -> Self { Self { en: en.into(), zh: zh.into() } }
}
impl std::fmt::Display for Problem { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str(&self.en) } }
impl From<std::io::Error> for Problem {
    fn from(e: std::io::Error) -> Self {
        if e.kind() == std::io::ErrorKind::StorageFull || e.raw_os_error() == Some(28) { return Self::new("The disk is full.", "硬盘满了。"); }
        if e.kind() == std::io::ErrorKind::PermissionDenied { return Self::new("The system does not allow access to this file.", "系统不允许访问这个文件。"); }
        Self::new(format!("Reading or writing failed: {e}"), format!("读写失败：{e}"))
    }
}
pub type Result<T> = std::result::Result<T, Problem>;
