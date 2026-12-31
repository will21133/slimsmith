//! Copies of a project that AI tools make for a task (git worktrees). They are often as large as the project
//! and stay when the task is done. The commits live in the project itself, but a copy can hold files that
//! exist nowhere else: changes that were not committed, and files that git was told to ignore.
use crate::chats::{many, Chat};
use crate::places::Places;
use crate::works::{can_be_made_again, tree};
use serde::Serialize;
use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Serialize, Clone, Debug, Default)]
pub struct Copy {
    pub path: PathBuf,
    /// The project it was made from
    pub main: PathBuf,
    pub branch: Option<String>,
    /// "claude", "codex" or "" when it is not in a folder of a tool
    pub by: &'static str,
    pub disk: u64,
    pub files: u64,
    /// Last time something happened in it
    pub modified: u64,
    /// Changed or new files that are in no commit
    pub changed: Vec<String>,
    /// Files git ignores and no program can make again
    pub ignored: Vec<(String, u64)>,
    /// Commits that no branch holds
    pub loose: u64,
    pub locked: bool,
    /// A merge or a rebase is not finished
    pub unfinished: bool,
    pub busy: bool,
    /// Another copy lies inside
    pub holds: bool,
    /// git could tell all this
    pub known: bool,
}
impl Copy {
    /// Nothing in it would be missed
    pub fn spare(&self) -> bool { self.known && !self.by.is_empty() && self.changed.is_empty() && self.ignored.is_empty() && self.loose == 0 && !self.locked && !self.unfinished && !self.busy && !self.holds }
}
fn git(at: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let mut c = std::process::Command::new("git");
    // Only looks: takes no locks, starts no helper the project names, asks nothing
    c.arg("-C").arg(at).args(["-c", "core.fsmonitor=false", "-c", "core.untrackedCache=false", "-c", "core.hooksPath="]).args(args).env("GIT_OPTIONAL_LOCKS", "0").env("GIT_TERMINAL_PROMPT", "0").env_remove("GIT_DIR").env_remove("GIT_WORK_TREE").stdin(std::process::Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    c.output().ok().filter(|o| o.status.success()).map(|o| o.stdout)
}
fn line(at: &Path, args: &[&str]) -> Option<String> { git(at, args).map(|o| String::from_utf8_lossy(&o).trim().to_string()) }

/// The project a folder belongs to: the one with the real `.git` folder
fn project_of(p: &Path) -> Option<PathBuf> {
    let up = p.ancestors().find(|a| a.join(".git").exists())?;
    let dot = up.join(".git");
    if dot.is_dir() { return Some(up.to_path_buf()); }
    let t = fs::read_to_string(&dot).ok()?;
    let d = up.join(t.trim().strip_prefix("gitdir:")?.trim());
    // …/.git/worktrees/name
    let w = d.parent()?;
    if w.file_name()? != "worktrees" { return None; }
    let g = fs::canonicalize(w.parent()?).ok()?;
    (g.file_name()? == ".git").then(|| g.parent().map(clean)).flatten()
}
/// Windows writes canonical paths as \\?\C:\…, which other programs do not like
fn clean(p: &Path) -> PathBuf { p.to_str().and_then(|s| s.strip_prefix(r"\\?\")).filter(|s| !s.starts_with("UNC")).map(PathBuf::from).unwrap_or_else(|| p.to_path_buf()) }
/// Folder of the copy, and where the project keeps its state
fn copies_of(main: &Path) -> Vec<(PathBuf, PathBuf)> {
    fs::read_dir(main.join(".git/worktrees")).into_iter().flatten().flatten().filter_map(|e| {
        let own = e.path();
        let to = own.join(fs::read_to_string(own.join("gitdir")).ok()?.trim());
        let at = clean(&fs::canonicalize(to.parent()?).ok()?);
        (at.join(".git").is_file() && at != main).then_some((at, own))
    }).collect()
}
fn maker(p: &Path) -> &'static str {
    let c: Vec<_> = p.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    if c.windows(2).any(|w| w[0] == ".claude" && w[1] == "worktrees") { "claude" } else if c.windows(2).any(|w| w[0] == ".codex" && w[1] == "worktrees") { "codex" } else { "" }
}
/// Whether a folder, as a chat wrote it down, lies in another. Windows does not mind large and small letters or the kind of slash.
fn within(folder: &str, at: &Path) -> bool {
    let same = |s: String| if cfg!(windows) { s.replace('/', "\\").to_lowercase() } else { s };
    Path::new(&same(folder.to_string())).starts_with(same(at.to_string_lossy().into_owned()))
}
fn time(p: &Path) -> u64 { fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0) }

/// Folders in which some program works right now, without the git commands this program started itself
#[cfg(unix)]
fn work_places() -> HashSet<PathBuf> {
    others(&crate::slim::lsof(&["-d", "cwd", "-F", "pRn"]), std::process::id())
}
/// Each program: a line with p and its number, one with R and the number of the one that started it, then n and the folder
#[cfg(unix)]
fn others(said: &[u8], me: u32) -> HashSet<PathBuf> {
    let (me, mut mine, mut out) = (me.to_string(), false, HashSet::new());
    for l in said.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
        let rest = &l[1..];
        match l[0] { b'p' => mine = rest == me.as_bytes(), b'R' => mine |= rest == me.as_bytes(), b'n' if !mine && rest.starts_with(b"/") => { out.insert(crate::slim::named(rest)); } _ => {} }
    }
    out
}
#[cfg(not(unix))]
fn work_places() -> HashSet<PathBuf> { HashSet::new() }

fn look(at: &Path, own: &Path, main: &Path, chats: &[Chat], busy: &HashSet<PathBuf>) -> Copy {
    let (disk, files, newest) = tree(at);
    let mut c = Copy { path: at.to_path_buf(), main: main.to_path_buf(), by: maker(at), disk, files, ..Default::default() };
    let talked = chats.iter().filter(|x| within(&x.project, at)).map(|x| x.modified).max().unwrap_or(0);
    c.modified = [newest, talked, time(&own.join("HEAD")), time(&own.join("logs/HEAD")), time(&own.join("index"))].into_iter().max().unwrap();
    c.locked = own.join("locked").exists();
    c.unfinished = ["rebase-merge", "rebase-apply", "MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "BISECT_LOG"].iter().any(|f| own.join(f).exists());
    c.busy = busy.iter().any(|b| b.starts_with(at));
    c.branch = fs::read_to_string(own.join("HEAD")).ok().and_then(|h| h.trim().strip_prefix("ref: refs/heads/").map(String::from));
    let (Some(s), Some(n)) = (git(at, &["status", "--porcelain=v1", "-z", "--ignored=matching", "--untracked-files=normal", "--ignore-submodules=none"]), line(at, &["rev-list", "--count", "HEAD", "--not", "--branches", "--tags", "--remotes"])) else { return c };
    let mut l = s.split(|b| *b == 0).filter(|x| x.len() > 3);
    while let Some(e) = l.next() {
        let name = String::from_utf8_lossy(&e[3..]).into_owned();
        if e[0] == b'R' || e[0] == b'C' { l.next(); }
        if e.starts_with(b"!!") {
            let p = at.join(name.trim_end_matches('/'));
            if can_be_made_again(&p) || matches!(p.file_name().and_then(|n| n.to_str()), Some(".DS_Store" | "Thumbs.db")) { continue; }
            c.ignored.push((name, if p.is_dir() { tree(&p).0 } else { crate::compress::on_disk(&p) }));
        } else { c.changed.push(name); }
    }
    c.ignored.sort_by_key(|i| std::cmp::Reverse(i.1));
    c.loose = n.parse().unwrap_or(1);
    c.known = true;
    c
}
/// Every copy of every project the chats and session folders speak of
fn find(places: &Places, chats: &[Chat]) -> Vec<(PathBuf, PathBuf, PathBuf)> {
    let mut from: BTreeSet<PathBuf> = chats.iter().map(|c| PathBuf::from(&c.project)).filter(|p| p.is_absolute()).collect();
    from.extend(crate::works::folders(places).iter().flat_map(|w| walkdir::WalkDir::new(w).max_depth(2).into_iter().flatten().filter(|e| e.file_name() == ".git").filter_map(|e| e.path().parent().map(Path::to_path_buf))));
    if let Some(c) = places.codex.first().and_then(|c| c.parent()) { from.extend(walkdir::WalkDir::new(c.join("worktrees")).max_depth(3).into_iter().flatten().filter(|e| e.file_name() == ".git").filter_map(|e| e.path().parent().map(Path::to_path_buf))); }
    let main: BTreeSet<PathBuf> = many(&from.into_iter().collect::<Vec<_>>(), |p| project_of(p)).into_iter().flatten().collect();
    let mut seen = HashSet::new();
    main.iter().flat_map(|m| copies_of(m).into_iter().map(|(a, o)| (a, o, m.clone()))).filter(|x| seen.insert(x.0.clone())).collect()
}
pub fn list(places: &Places, chats: &[Chat]) -> Vec<Copy> {
    let (l, busy) = (find(places, chats), work_places());
    let mut out = many(&l, |(at, own, main)| look(at, own, main, chats, &busy));
    for c in &mut out { c.holds = l.iter().any(|x| x.0 != c.path && x.0.starts_with(&c.path)); }
    out.sort_by_key(|c| std::cmp::Reverse(c.disk));
    out
}
/// One copy, looked at anew right before something is done to it
pub fn again(places: &Places, chats: &[Chat], p: &Path) -> Option<Copy> {
    let l = find(places, chats);
    let (at, own, main) = l.iter().find(|x| x.0 == p)?;
    let mut c = look(at, own, main, chats, &work_places());
    c.holds = l.iter().any(|x| x.0 != *at && x.0.starts_with(at));
    Some(c)
}

#[derive(Serialize, Clone, Debug)]
pub struct Snapshots { pub path: PathBuf, pub count: usize, pub disk: u64 }
/// Projects in which Codex keeps snapshots of all files, without ever clearing them
pub fn snapshots(places: &Places, chats: &[Chat]) -> Vec<Snapshots> {
    let from: BTreeSet<PathBuf> = chats.iter().map(|c| PathBuf::from(&c.project)).filter(|p| p.is_absolute() && !p.starts_with(&places.own)).collect();
    let main: BTreeSet<PathBuf> = many(&from.into_iter().collect::<Vec<_>>(), |p| project_of(p)).into_iter().flatten().collect();
    many(&main.into_iter().collect::<Vec<_>>(), |m| {
        let count = line(m, &["for-each-ref", "--format=x", "refs/codex"])?.lines().count();
        if count == 0 { return None; }
        let disk = line(m, &["count-objects", "-v"])?.lines().find_map(|l| l.strip_prefix("size: ")?.parse::<u64>().ok())? * 1024;
        Some(Snapshots { path: m.clone(), count, disk })
    }).into_iter().flatten().filter(|s| s.disk > 100 << 20).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folders_are_compared_as_the_system_does() {
        assert!(within("/code/shop/.claude/worktrees/a/src", Path::new("/code/shop/.claude/worktrees/a")));
        assert!(!within("/code/shop/.claude/worktrees/ab", Path::new("/code/shop/.claude/worktrees/a")));
        assert_eq!(within("c:/users/Me/shop", Path::new(r"C:\Users\me\shop")), cfg!(windows));
    }
    #[cfg(unix)]
    #[test]
    fn own_helpers_do_not_count_as_use() {
        let said = b"p10\nR1\nfcwd\nn/a\np77\nR1\nfcwd\nn/own\np78\nR77\nfcwd\nn/helper\np79\nR10\nfcwd\nn/b c\n";
        assert_eq!(others(said, 77), HashSet::from([PathBuf::from("/a"), PathBuf::from("/b c")]));
    }
}
