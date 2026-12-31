//! Compression by the system: programs that read the file get the original text.
use crate::{Problem, Result};
use std::path::Path;

#[cfg(target_os = "macos")]
mod sys {
    use super::*;
    use applesauce::{compressor::Kind, progress::{Progress, SkipReason, Task}, FileCompressor};
    use std::sync::Mutex;
    struct Say(Mutex<Option<String>>);
    struct Nothing;
    impl Task for Nothing { fn increment(&self, _: u64) {} fn error(&self, _: &str) {} }
    impl Progress for Say {
        type Task = Nothing;
        fn error(&self, _: &Path, m: &str) { *self.0.lock().unwrap() = Some(m.to_string()); }
        fn file_skipped(&self, _: &Path, _: SkipReason) {}
        fn file_task(&self, _: &Path, _: u64) -> Nothing { Nothing }
    }
    pub fn squeeze(p: &Path) -> Result<()> {
        static ONE: Mutex<Option<FileCompressor>> = Mutex::new(None);
        let say = Say(Mutex::new(None));
        ONE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(FileCompressor::new).recursive_compress([p], Kind::Lzfse, 0.97, 5, &say, true);
        match say.0.into_inner().unwrap() { Some(m) => Err(Problem::new(format!("The system could not compress the file: {m}"), format!("系统压缩失败：{m}"))), None => Ok(()) }
    }
    pub fn on_disk(p: &Path) -> u64 { use std::os::unix::fs::MetadataExt; std::fs::metadata(p).map(|m| m.blocks() * 512).unwrap_or(0) }
}
#[cfg(windows)]
mod sys {
    use super::*;
    use std::os::windows::{ffi::OsStrExt, process::CommandExt};
    pub fn squeeze(p: &Path) -> Result<()> {
        // Part of Windows 10 and 11
        let o = std::process::Command::new("compact.exe").args(["/C", "/F", "/Q", "/EXE:LZX"]).arg(p).creation_flags(0x0800_0000).output()?;
        if o.status.success() { Ok(()) } else { Err(Problem::new("Windows could not compress the file.", "Windows 压缩失败。")) }
    }
    #[link(name = "kernel32")]
    extern "system" { fn GetCompressedFileSizeW(name: *const u16, high: *mut u32) -> u32; fn GetLastError() -> u32; }
    pub fn on_disk(p: &Path) -> u64 {
        let w: Vec<u16> = p.as_os_str().encode_wide().chain([0]).collect();
        let mut high = 0u32;
        // SAFETY: the name ends with a zero, `high` lives through the call
        let low = unsafe { GetCompressedFileSizeW(w.as_ptr(), &mut high) };
        if low == u32::MAX && unsafe { GetLastError() } != 0 { return std::fs::metadata(p).map(|m| m.len()).unwrap_or(0); }
        ((high as u64) << 32) | low as u64
    }
}
#[cfg(not(any(windows, target_os = "macos")))]
mod sys {
    use super::*;
    pub fn squeeze(_: &Path) -> Result<()> { Err(Problem::new("This system has no compression that programs do not notice.", "这个系统没有透明压缩。")) }
    pub fn on_disk(p: &Path) -> u64 { use std::os::unix::fs::MetadataExt; std::fs::metadata(p).map(|m| m.blocks() * 512).unwrap_or(0) }
}
pub use sys::{on_disk, squeeze};
