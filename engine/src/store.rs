//! The picture folder: every picture once, named by its content, and a log of what was done.
use crate::media::{hex, Hash, Kind};
use crate::{Problem, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub struct Store { pub root: PathBuf }
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Entry {
    pub time: u64,
    pub path: PathBuf,
    /// Content before and after, so that a restored file can be compared with the original
    pub before: String,
    pub after: String,
    pub disk_before: u64,
    pub disk_after: u64,
    pub pictures: u64,
}
static SEQ: AtomicU64 = AtomicU64::new(0);
pub fn sha(b: &[u8]) -> Hash { Sha256::digest(b).into() }
pub fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

const README: &str = "This folder holds the only copy of the pictures from your old AI chats.\nDo not delete it. Slimsmith puts the pictures back into a chat when you restore it.\n\n这个文件夹里是旧 AI 聊天中截图的唯一一份，请不要删除。\n在 Slimsmith 里还原聊天时，会把图片放回去。\n";

/// Hands the file to the disk. On the Mac `sync_all` also empties the disk's own cache, which is slow for every single picture.
#[cfg(target_os = "macos")]
fn settle(f: &File) -> std::io::Result<()> {
    // SAFETY: the file is open
    if unsafe { libc::fsync(std::os::fd::AsRawFd::as_raw_fd(f)) } == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}
#[cfg(not(target_os = "macos"))]
fn settle(f: &File) -> std::io::Result<()> { f.sync_all() }

impl Store {
    pub fn new(own: &Path) -> Self { Self { root: own.to_path_buf() } }
    pub fn pictures(&self) -> PathBuf { self.root.join("pictures") }
    fn place(&self, h: &Hash, ext: &str) -> PathBuf { let x = hex(h); self.pictures().join(&x[..2]).join(format!("{x}.{ext}")) }
    pub fn find(&self, h: &Hash) -> Option<PathBuf> { ["png", "jpg"].iter().map(|e| self.place(h, e)).find(|p| p.is_file()) }
    /// The picture, checked against its name
    pub fn read(&self, h: &Hash) -> Result<Vec<u8>> {
        let p = self.find(h).ok_or_else(|| Problem::new(format!("The picture {} is missing from the picture folder.", &hex(h)[..12]), format!("图片文件夹里缺少图片 {}。", &hex(h)[..12])))?;
        let b = fs::read(p)?;
        if sha(&b) != *h { return Err(Problem::new(format!("The picture {} is damaged.", &hex(h)[..12]), format!("图片 {} 已损坏。", &hex(h)[..12]))); }
        Ok(b)
    }
    /// Puts a picture away. `slim::shrink` empties the cache of the disk once, before the chat is exchanged.
    pub fn keep(&self, b: &[u8], h: &Hash, kind: Kind) -> Result<()> {
        let p = self.place(h, kind.ext());
        if let Ok(m) = fs::metadata(&p) { if m.len() == b.len() as u64 && fs::read(&p).map(|x| sha(&x) == *h).unwrap_or(false) { return Ok(()); } }
        let dir = p.parent().unwrap();
        if !self.pictures().is_dir() { fs::create_dir_all(self.pictures())?; fs::write(self.pictures().join("README.txt"), README)?; }
        fs::create_dir_all(dir)?;
        let tmp = dir.join(format!(".{}-{}.tmp", std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed)));
        let done = (|| -> Result<()> { let mut f = File::create(&tmp)?; f.write_all(b)?; settle(&f)?; drop(f); fs::rename(&tmp, &p)?; Ok(()) })();
        if done.is_err() { let _ = fs::remove_file(&tmp); }
        done
    }
    fn log(&self) -> PathBuf { self.root.join("log.jsonl") }
    pub fn note(&self, e: &Entry) -> Result<()> {
        fs::create_dir_all(&self.root)?;
        let mut f = OpenOptions::new().create(true).append(true).open(self.log())?;
        let mut l = serde_json::to_string(e).unwrap(); l.push('\n');
        f.write_all(l.as_bytes())?;
        f.sync_all()?;
        Ok(())
    }
    pub fn entries(&self) -> Vec<Entry> {
        File::open(self.log()).map(|f| BufReader::new(f).lines().map_while(|l| l.ok()).filter_map(|l| serde_json::from_str(&l).ok()).collect()).unwrap_or_default()
    }
    pub fn size(&self) -> (u64, u64) {
        walkdir::WalkDir::new(self.pictures()).into_iter().flatten().filter(|e| e.file_type().is_file() && !e.path().ends_with("README.txt")).filter_map(|e| e.metadata().ok()).fold((0, 0), |(n, b), m| (n + 1, b + m.len()))
    }
}
