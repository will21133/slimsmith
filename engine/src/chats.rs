//! The chats on the disk, with the project they belong to and how they began.
use crate::compress::on_disk;
use crate::places::{Places, Tool};
use crate::store::{Entry, Store};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

#[derive(Serialize, Clone, Debug)]
pub struct Chat {
    pub path: PathBuf,
    pub tool: Tool,
    /// Folder the chat was about
    pub project: String,
    /// How the first request began
    pub title: String,
    pub size: u64,
    pub disk: u64,
    pub modified: u64,
    pub slim: bool,
    /// What it took before it was made slim
    pub was: u64,
    /// Expected need after shrinking, once it has been looked at
    pub guess: Option<u64>,
}
/// The first lines: folder and first request
fn head(p: &Path, tool: Tool) -> (Option<String>, Option<String>) {
    let (mut cwd, mut title) = (None, None);
    let Ok(f) = File::open(p) else { return (None, None) };
    for l in BufReader::new(f.take(if tool == Tool::Codex { 3_000_000 } else { 400_000 })).split(b'\n').take(200).map_while(|l| l.ok()) {
        let Ok(v) = serde_json::from_slice::<Value>(&l) else { continue };
        let b = if tool == Tool::Codex { &v["payload"] } else { &v };
        if cwd.is_none() { cwd = b["cwd"].as_str().map(String::from); }
        if title.is_none() {
            let m = if tool == Tool::Codex { b } else { &v["message"] };
            if b["type"] == "user_message" { title = b["message"].as_str().and_then(first_words); }
            else if m["role"] == "user" && !v["isMeta"].as_bool().unwrap_or(false) {
                title = match &m["content"] { Value::String(s) => first_words(s), Value::Array(a) => a.iter().find_map(|x| x["text"].as_str().and_then(first_words)), _ => None };
            }
        }
        if cwd.is_some() && title.is_some() { break; }
    }
    (cwd, title)
}
/// Not what a program put in front of the request
fn first_words(t: &str) -> Option<String> {
    let t = t.trim();
    if t.is_empty() || t.starts_with('<') || t.starts_with("# AGENTS") || t.starts_with("Caveat:") { return None; }
    let l: String = t.lines().next()?.chars().take(90).collect();
    Some(l.trim().to_string())
}
pub fn files(places: &Places) -> Vec<(PathBuf, Tool)> {
    let mut l = Vec::new();
    for (root, tool) in std::iter::once((&places.claude, Tool::Claude)).chain(places.codex.iter().map(|c| (c, Tool::Codex))) {
        l.extend(walkdir::WalkDir::new(root).into_iter().flatten().filter(|e| e.file_type().is_file() && e.path().extension().is_some_and(|x| x == "jsonl")).map(|e| (e.into_path(), tool)));
    }
    l
}
pub fn many<T: Sync, R: Send>(l: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let (next, out) = (AtomicUsize::new(0), Mutex::new(Vec::with_capacity(l.len())));
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map(|n| n.get().min(8)).unwrap_or(2) {
        s.spawn(|| loop { let i = next.fetch_add(1, Ordering::Relaxed); let Some(x) = l.get(i) else { break }; let r = f(x); out.lock().unwrap().push((i, r)); });
    });
    let mut o = out.into_inner().unwrap();
    o.sort_by_key(|x| x.0);
    o.into_iter().map(|x| x.1).collect()
}
pub fn list(places: &Places, seen: &Looks) -> Vec<Chat> {
    let mut log: HashMap<PathBuf, Entry> = HashMap::new();
    // The last note counts; what the chat took at first is the largest
    for mut e in Store::new(&places.own).entries() { if let Some(o) = log.get(&e.path) { e.disk_before = e.disk_before.max(o.disk_before); } log.insert(e.path.clone(), e); }
    let all = files(places);
    let mut l: Vec<Chat> = many(&all, |(p, tool)| {
        let m = fs::metadata(p).ok()?;
        let modified = m.modified().ok()?.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let (cwd, title) = head(p, *tool);
        let disk = on_disk(p);
        let slim = log.get(p).is_some_and(|e| disk < m.len() && disk <= e.disk_after + e.disk_after / 4 + 65536);
        let top = |r: &PathBuf| p.strip_prefix(r).ok().and_then(|x| x.components().next()).map(|x| x.as_os_str().to_string_lossy().into_owned());
        let project = cwd.unwrap_or_else(|| if *tool == Tool::Claude { top(&places.claude).unwrap_or_default() } else { String::new() });
        Some(Chat { path: p.clone(), tool: *tool, project, title: title.unwrap_or_default(), size: m.len(), disk, modified, slim, was: if slim { log[p].disk_before } else { disk }, guess: if slim { None } else { seen.get(p, m.len(), modified) } })
    }).into_iter().flatten().collect();
    l.sort_by_key(|c| std::cmp::Reverse(c.disk));
    l
}

/// What `slim::look` found, kept between starts
#[derive(Default, Serialize, Deserialize)]
pub struct Looks(HashMap<PathBuf, (u64, u64, u64)>);
impl Looks {
    fn file(p: &Places) -> PathBuf { p.own.join("looked.json") }
    pub fn load(p: &Places) -> Self { fs::read(Self::file(p)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    pub fn save(&self, p: &Places) { let _ = fs::create_dir_all(&p.own); let _ = fs::write(Self::file(p), serde_json::to_vec(self).unwrap()); }
    pub fn get(&self, p: &Path, len: u64, modified: u64) -> Option<u64> { self.0.get(p).filter(|x| x.0 == len && x.1 == modified).map(|x| x.2) }
    pub fn put(&mut self, p: PathBuf, len: u64, modified: u64, need: u64) { self.0.insert(p, (len, modified, need)); }
}
