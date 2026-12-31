//! Folders the Claude app made for sessions without a project. They can hold real work, so nothing here is
//! ever removed by itself, and only to the bin.
use crate::chats::many;
use crate::compress::on_disk;
use crate::places::Places;
use crate::{Problem, Result};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Serialize, Clone, Debug)]
pub struct Work {
    pub path: PathBuf,
    pub disk: u64,
    pub files: u64,
    pub modified: u64,
    /// Code history inside: probably a project
    pub git: bool,
    /// Parts that a program can make again (node_modules, build output, virtual environments)
    pub again: Vec<(PathBuf, u64)>,
    /// Largest things at the top, to recognise the folder
    pub holds: Vec<(String, u64)>,
}
pub fn can_be_made_again(p: &Path) -> bool {
    let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let up = p.parent().unwrap_or(p);
    match n {
        "node_modules" => up.join("package.json").is_file(),
        "target" => p.join("CACHEDIR.TAG").is_file() && up.join("Cargo.toml").is_file(),
        ".venv" | "venv" => p.join("pyvenv.cfg").is_file(),
        "__pycache__" => true,
        _ => false,
    }
}
pub fn tree(p: &Path) -> (u64, u64, u64) {
    walkdir::WalkDir::new(p).into_iter().flatten().filter(|e| e.file_type().is_file()).fold((0, 0, 0), |(d, n, t), e| {
        let m = e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
        (d + on_disk(e.path()), n + 1, t.max(m))
    })
}
/// The session folders stand three levels down
pub fn folders(places: &Places) -> Vec<PathBuf> { places.works().iter().flat_map(|r| walkdir::WalkDir::new(r).min_depth(3).max_depth(3).into_iter().flatten().filter(|e| e.file_type().is_dir()).map(|e| e.into_path())).collect() }
pub fn list(places: &Places) -> Vec<Work> {
    let mut l: Vec<Work> = many(&folders(places), |p| {
        let (mut again, mut git) = (Vec::new(), false);
        let mut w = walkdir::WalkDir::new(p).into_iter();
        while let Some(e) = w.next() {
            let Ok(e) = e else { continue };
            if !e.file_type().is_dir() { continue; }
            if e.file_name() == ".git" { git = true; w.skip_current_dir(); }
            else if can_be_made_again(e.path()) { let d = tree(e.path()).0; if d > 1 << 20 { again.push((e.path().to_path_buf(), d)); } w.skip_current_dir(); }
        }
        let mut holds: Vec<(String, u64)> = fs::read_dir(p).into_iter().flatten().flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), if e.path().is_dir() { tree(&e.path()).0 } else { on_disk(&e.path()) })).collect();
        holds.sort_by_key(|h| std::cmp::Reverse(h.1));
        holds.truncate(5);
        let (disk, files, modified) = tree(p);
        Work { path: p.clone(), disk, files, modified, git, again, holds }
    });
    l.retain(|w| w.files > 0);
    l.sort_by_key(|w| std::cmp::Reverse(w.disk));
    l
}
/// What may go to the bin from here: a whole session folder, or a part of one that can be made again
pub fn may(places: &Places, p: &Path) -> bool {
    !p.components().any(|c| matches!(c, std::path::Component::ParentDir)) && (folders(places).iter().any(|f| f == p) || (places.works().iter().any(|w| p.starts_with(w) && p != w) && can_be_made_again(p)))
}
/// To the bin of the computer. Nothing is ever deleted for good.
pub fn to_bin(places: &Places, p: &Path) -> Result<()> {
    if let Some(b) = &places.bin {
        fs::create_dir_all(b)?;
        let n = fs::read_dir(b)?.count();
        return Ok(fs::rename(p, b.join(format!("{n} {}", p.file_name().unwrap_or_default().to_string_lossy())))?);
    }
    #[allow(unused_mut)]
    let mut t = trash::TrashContext::default();
    #[cfg(target_os = "macos")]
    { use trash::macos::{DeleteMethod, TrashContextExtMacos}; t.set_delete_method(DeleteMethod::NsFileManager); }
    t.delete(p).map_err(|e| Problem::new(format!("It could not be moved to the bin: {e}"), format!("没能移到废纸篓：{e}")))
}
