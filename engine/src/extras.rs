//! Other large things AI tools leave behind: some can go, some only look as if they could.
use crate::compress::on_disk;
use crate::places::Places;
use crate::works::{to_bin, tree};
use crate::{copies, Problem, Result};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize, Clone, Debug)]
pub struct Extra {
    pub key: &'static str,
    /// Folder to show
    pub path: PathBuf,
    pub disk: u64,
    /// What "remove" would move to the bin; empty: only shown
    pub items: Vec<PathBuf>,
    /// This program has to be closed first
    pub close: Option<&'static str>,
    pub count: usize,
}
fn size(p: &Path) -> u64 { if p.is_dir() { tree(p).0 } else { on_disk(p) } }
fn kids(p: &Path) -> Vec<PathBuf> { fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect() }
fn older(p: &Path, days: f64) -> bool { fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs_f64() > days * 86400.0) }

/// Programs that are running, with their paths
fn running(places: &Places) -> String {
    if places.bin.is_some() { return std::env::var("SLIMSMITH_RUNNING").unwrap_or_default(); }
    #[cfg(windows)]
    let o = std::os::windows::process::CommandExt::creation_flags(std::process::Command::new("tasklist").args(["/FO", "CSV", "/NH"]), 0x0800_0000).output();
    #[cfg(not(windows))]
    let o = std::process::Command::new("ps").args(["-axo", "comm="]).output();
    // Without an answer nothing counts as closed
    o.ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_else(|| "Claude.app/ ChatGPT.app/ Codex.app/ claude.exe chatgpt.exe codex.exe".into())
}
fn open(run: &str, app: &str) -> bool { let r = run.to_lowercase(); let a = app.to_lowercase(); r.contains(&format!("{a}.app/")) || r.contains(&format!("\"{a}.exe\"")) || r.contains(&format!(" {a}.exe")) }
fn version(p: &Path) -> Option<Vec<u32>> { p.file_name()?.to_str()?.split('.').map(|x| x.parse().ok()).collect::<Option<Vec<u32>>>().filter(|v| v.len() == 3) }

pub fn list(places: &Places, chats: &[crate::chats::Chat], days: f64) -> Vec<Extra> {
    let run = running(places);
    let (claude, codex) = (open(&run, "Claude").then_some("Claude"), (open(&run, "ChatGPT") || open(&run, "Codex")).then_some("ChatGPT / Codex"));
    let (home, dot) = (&places.home, places.claude.parent().unwrap_or(&places.home).to_path_buf());
    let codex_home = places.codex[0].parent().unwrap_or(home).to_path_buf();
    let mut l: Vec<Extra> = Vec::new();
    let mut add = |key, path: PathBuf, items: Vec<PathBuf>, close| { let disk = items.iter().map(|p| size(p)).sum(); let count = items.len(); if disk > 5 << 20 { l.push(Extra { key, path, disk, items, close, count }); } };
    // Can go: made again when needed, or of no use any more
    add("debug", dot.join("debug"), kids(&dot.join("debug")).into_iter().filter(|p| p.is_file() && older(p, days)).collect(), None);
    let logs: Vec<PathBuf> = [home.join("Library/Logs/Claude"), home.join("Library/Logs/com.openai.codex")].into_iter().chain(places.claude_app.iter().map(|a| a.join("logs"))).collect();
    for d in logs { let i = walkdir::WalkDir::new(&d).into_iter().flatten().filter(|e| e.file_type().is_file() && older(e.path(), days)).map(|e| e.into_path()).collect(); add("logs", d, i, None); }
    for a in &places.claude_app {
        let mut v: Vec<(Vec<u32>, PathBuf)> = kids(&a.join("claude-code")).into_iter().filter(|p| p.is_dir()).filter_map(|p| Some((version(&p)?, p))).collect();
        v.sort();
        v.pop();
        add("versions", a.join("claude-code"), v.into_iter().map(|x| x.1).filter(|p| !run.contains(&*p.to_string_lossy())).collect(), None);
        // The disk of the sandbox only ever grows. It is made anew from the packed copy beside it.
        for b in kids(&a.join("vm_bundles")) { for n in ["rootfs.img", "rootfs.vhdx"] {
            let (disk, packed) = (b.join(n), kids(&b).iter().any(|p| p.file_name().is_some_and(|f| f.to_string_lossy() == format!("{n}.zst"))));
            if disk.is_file() { if packed { add("vm", b.clone(), vec![disk], claude); } }
        } }
    }
    let caches = home.join("Library/Caches");
    add("updates", caches.join("com.anthropic.claudefordesktop.ShipIt"), kids(&caches.join("com.anthropic.claudefordesktop.ShipIt")).into_iter().filter(|p| p.is_dir()).collect(), claude);
    add("updates", caches.join("com.openai.codex.ShipIt"), kids(&caches.join("com.openai.codex.ShipIt")).into_iter().filter(|p| p.is_dir()).collect(), codex);
    add("codex_cache", caches.join("Codex"), kids(&caches.join("Codex")), codex);
    l.sort_by_key(|e| std::cmp::Reverse(e.disk));
    // Only shown
    let mut shown: Vec<Extra> = Vec::new();
    let mut show = |key, path: PathBuf, count| { let disk = size(&path); if path.exists() && disk > 10 << 20 { shown.push(Extra { key, path, disk, items: vec![], close: None, count }); } };
    for s in copies::snapshots(places, chats) { show("snapshots", s.path.join(".git/objects"), s.count); }
    show("codex_images", codex_home.join("generated_images"), 0);
    show("codex_history", codex_home.join("thread_history_1.sqlite"), 0);
    show("codex_logs", codex_home.join("logs_2.sqlite"), 0);
    show("claude_files", dot.join("file-history"), 0);
    for (k, p) in [("cursor", ".cursor"), ("gemini", ".gemini"), ("ollama", ".ollama"), ("lmstudio", ".lmstudio"), ("huggingface", ".cache/huggingface")] { show(k, home.join(p), 0); }
    shown.sort_by_key(|e| std::cmp::Reverse(e.disk));
    l.extend(shown);
    l
}
/// Moves what is listed now under this name and folder to the bin
pub fn clear(places: &Places, chats: &[crate::chats::Chat], days: f64, key: &str, path: &Path) -> Result<u64> {
    let e = list(places, chats, days).into_iter().find(|e| e.key == key && e.path == path && !e.items.is_empty()).ok_or_else(|| Problem::new("There is nothing to remove any more.", "已经没有可以移除的了。"))?;
    if let Some(a) = e.close { return Err(Problem::new(format!("Quit {a} first."), format!("请先退出 {a}。"))); }
    let busy = crate::slim::in_use();
    if e.items.iter().any(|i| busy.iter().any(|b| b.starts_with(i))) && e.key != "logs" { return Err(Problem::new("A program is using these files. Quit it first.", "有程序正在使用这些文件，请先退出它。")); }
    let mut n = 0;
    for i in e.items.iter().filter(|i| !busy.contains(*i)) { let s = size(i); to_bin(places, i)?; n += s; }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn programs_are_recognised() {
        let mac = "/Applications/Claude.app/Contents/MacOS/Claude\n/usr/bin/ssh\n";
        assert!(open(mac, "Claude") && !open(mac, "ChatGPT") && !open(mac, "Codex"));
        let win = "\"Claude.exe\",\"4120\",\"Console\"\r\n\"chatgpt.exe\",\"8\"";
        assert!(open(win, "Claude") && open(win, "ChatGPT") && !open(win, "Codex"));
        // The command line tool lives in another place and is another program
        assert!(!open("/Users/me/.local/bin/claude\n", "Claude"));
        assert!(version(Path::new("a/2.1.10")) > version(Path::new("a/2.1.9")) && version(Path::new("a/new")).is_none());
    }
}
