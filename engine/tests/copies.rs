//! Copies of projects and leftovers: only what nobody would miss goes, and only to the bin.
use engine::{app::App, places::Places};
use serde_json::{json, Value};
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

fn git(at: &Path, a: &[&str]) { let o = Command::new("git").arg("-C").arg(at).args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"]).args(a).output().unwrap(); assert!(o.status.success(), "{a:?} {}", String::from_utf8_lossy(&o.stderr)); }
fn age(p: &Path, days: u64) {
    let t = SystemTime::now() - Duration::from_secs(days * 86400);
    for e in walkdir::WalkDir::new(p).into_iter().flatten().filter(|e| e.file_type().is_file()) { if let Ok(f) = OpenOptions::new().write(true).open(e.path()) { let _ = f.set_modified(t); } }
}
struct T { _dir: tempfile::TempDir, home: PathBuf, project: PathBuf, app: Arc<App> }
impl T {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        // Without links such as /var → /private/var, as git writes it
        let home = fs::canonicalize(dir.path()).unwrap();
        let home = home.to_str().unwrap().strip_prefix(r"\\?\").map(PathBuf::from).unwrap_or(home);
        let project = home.join("code/shop 店");
        fs::create_dir_all(&project).unwrap();
        git(&project, &["init", "-q", "-b", "main"]);
        fs::write(project.join(".gitignore"), "node_modules/\nnotes.txt\n").unwrap();
        fs::write(project.join("a.txt"), "one").unwrap();
        fs::write(project.join("package.json"), "{}").unwrap();
        git(&project, &["add", "."]);
        git(&project, &["commit", "-qm", "one"]);
        let mut p = Places::under(&home);
        p.bin = Some(home.join("Bin"));
        fs::create_dir_all(p.claude.join("x")).unwrap();
        fs::write(p.claude.join("x/a.jsonl"), format!("{}\n", json!({ "cwd": project, "type": "user" }))).unwrap();
        age(&p.claude, 60);
        Self { _dir: dir, home, project, app: App::new(p) }
    }
    fn copy(&self, name: &str) -> PathBuf { let at = self.project.join(".claude/worktrees").join(name); git(&self.project, &["worktree", "add", "-q", "-b", name, at.to_str().unwrap()]); at }
    /// Everything seems to have happened 30 days ago
    fn old(&self) { age(&self.project, 30); }
    fn list(&self) -> Vec<Value> { self.app.call("copies", &Value::Null).unwrap().as_array().unwrap().clone() }
    fn one(&self, p: &Path) -> Value { self.list().into_iter().find(|c| Path::new(c["path"].as_str().unwrap()) == p).unwrap_or_else(|| panic!("{p:?} in {:?}", self.list())) }
    fn clear(&self, l: &[&PathBuf], sure: bool) -> engine::app::Job { self.app.call("clear_copies", &json!({ "paths": l, "sure": sure })).unwrap(); while self.app.job().running { std::thread::sleep(Duration::from_millis(20)); } self.app.job() }
}
#[test]
fn only_copies_with_nothing_of_their_own_go() {
    let t = T::new();
    let (spare, built, changed, new, ignored, loose, locked, merging) = (t.copy("spare"), t.copy("built"), t.copy("changed"), t.copy("new"), t.copy("ignored"), t.copy("loose"), t.copy("locked"), t.copy("merging"));
    fs::create_dir_all(built.join("node_modules/x")).unwrap();
    fs::write(built.join("node_modules/x/i.js"), "x").unwrap();
    fs::write(changed.join("a.txt"), "two").unwrap();
    fs::write(new.join("idea 想法.txt"), "keep me").unwrap();
    // git calls this one clean, but the notes are nowhere else
    fs::write(ignored.join("notes.txt"), "only here").unwrap();
    git(&loose, &["checkout", "-q", "--detach"]);
    fs::write(loose.join("b.txt"), "b").unwrap();
    git(&loose, &["add", "."]);
    git(&loose, &["commit", "-qm", "on no branch"]);
    git(&t.project, &["worktree", "lock", locked.to_str().unwrap()]);
    fs::write(t.project.join(".git/worktrees/merging/MERGE_HEAD"), "x").unwrap();
    // A commit on a branch stays in the project, so it does not hold the copy back
    fs::write(spare.join("c.txt"), "c").unwrap();
    git(&spare, &["add", "."]);
    git(&spare, &["commit", "-qm", "on its branch"]);
    t.old();
    let all = [&spare, &built, &changed, &new, &ignored, &loose, &locked, &merging];
    assert_eq!(t.list().len(), all.len());
    assert_eq!(all.map(|p| t.one(p)["spare"] == true), [true, true, false, false, false, false, false, false]);
    assert_eq!(t.one(&new)["changed"][0], "idea 想法.txt");
    assert_eq!(t.one(&ignored)["ignored"][0][0], "notes.txt");
    assert_eq!(t.one(&loose)["loose"], 1);
    assert_eq!(t.one(&spare)["by"], "claude");
    let j = t.clear(&all, false);
    assert_eq!((j.files, j.failed.len()), (2, 6), "{j:?}");
    assert_eq!(all.map(|p| p.exists()), [false, false, true, true, true, true, true, true]);
    // The commit made in it is still in the project, and the folder works again when it is put back
    git(&t.project, &["cat-file", "-e", "spare:c.txt"]);
    let back = fs::read_dir(t.home.join("Bin")).unwrap().flatten().find(|e| e.file_name().to_string_lossy().ends_with("spare")).unwrap().path();
    fs::rename(back, &spare).unwrap();
    git(&spare, &["status"]);
    // With the word of the person the others go too, but not what is locked
    let j = t.clear(&[&new, &locked], true);
    assert_eq!((j.files, new.exists(), locked.exists()), (1, false, true));
}
#[test]
fn a_copy_that_changes_in_the_last_moment_stays() {
    let t = T::new();
    let (a, b) = (t.copy("a"), t.copy("b"));
    t.old();
    assert_eq!(t.one(&a)["spare"], true);
    fs::write(a.join("late.txt"), "written after the list was made").unwrap();
    // Nothing of its own, but used today
    fs::write(b.join("a.txt"), "one").unwrap();
    let j = t.clear(&[&a, &b], false);
    assert_eq!((j.files, a.exists(), b.exists()), (0, true, true), "{j:?}");
    // Neither the project itself nor any other folder is a copy
    let j = t.clear(&[&t.project, &t.home, &t.home.join("code")], true);
    assert_eq!((j.files, t.project.exists()), (0, true));
}
#[test]
fn leftovers_go_to_the_bin_and_the_rest_is_only_shown() {
    let t = T::new();
    let (big, days) = (vec![7u8; 6 << 20], 30);
    let claude = t.app.places.claude_app[0].clone();
    let put = |p: PathBuf| { fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(&p, &big).unwrap(); age(&p, days); p };
    let log = put(t.home.join(".claude/debug/old.txt"));
    let fresh = put(t.home.join(".claude/debug/new.txt"));
    age(&fresh, 0);
    let (v1, v2, v3) = (put(claude.join("claude-code/2.1.9/claude")), put(claude.join("claude-code/2.1.10/claude")), put(claude.join("claude-code/something/claude")));
    let disk = put(claude.join("vm_bundles/claudevm.bundle/rootfs.img"));
    let bare = put(claude.join("vm_bundles/other.bundle/rootfs.img"));
    fs::write(claude.join("vm_bundles/claudevm.bundle/rootfs.img.zst"), "packed").unwrap();
    let state = put(claude.join("vm_bundles/claudevm.bundle/sessiondata.img"));
    let mine = put(t.home.join(".codex/generated_images/a.png"));
    let clear = |key: &str, path: PathBuf| t.app.call("clear_extra", &json!({ "key": key, "path": path }));
    let l = t.app.call("extras", &Value::Null).unwrap();
    let keys: Vec<&str> = l.as_array().unwrap().iter().filter(|e| !e["items"].as_array().unwrap().is_empty()).map(|e| e["key"].as_str().unwrap()).collect();
    assert_eq!(keys.len(), 3, "{l:#}");
    clear("debug", t.home.join(".claude/debug")).unwrap();
    assert!(!log.exists() && fresh.exists());
    // 2.1.10 is newer than 2.1.9
    clear("versions", claude.join("claude-code")).unwrap();
    assert!(!v1.exists() && v2.exists() && v3.exists());
    // Only the disk that can be made again from the packed copy
    clear("vm", claude.join("vm_bundles/claudevm.bundle")).unwrap();
    assert!(!disk.exists() && state.exists() && bare.exists());
    assert!(clear("vm", claude.join("vm_bundles/other.bundle")).is_err());
    assert!(clear("codex_images", t.home.join(".codex/generated_images")).is_err() && mine.exists());
    assert!(clear("debug", t.home.clone()).is_err());
}

#[test]
fn looking_twice_at_once_changes_nothing_and_real_use_is_seen() {
    let t = T::new();
    let l: Vec<PathBuf> = (0..6).map(|i| t.copy(&format!("c{i}"))).collect();
    t.old();
    std::thread::scope(|s| for _ in 0..4 { s.spawn(|| for c in t.list() { assert_eq!(c["busy"], false, "{c}"); }); });
    // Another program that works in a copy, started by someone else
    #[cfg(unix)]
    {
        let o = Command::new("sh").args(["-c", "sleep 20 >/dev/null 2>&1 & echo $!"]).current_dir(&l[0]).output().unwrap();
        let busy = t.one(&l[0])["busy"] == true;
        let _ = Command::new("kill").arg(String::from_utf8_lossy(&o.stdout).trim()).status();
        assert!(busy);
    }
    let _ = l;
}
