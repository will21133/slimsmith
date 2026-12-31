//! One door for the window, the assistant and the tests: a name, what is wanted, an answer.
use crate::chats::{self, Chat, Looks};
use crate::places::Places;
use crate::slim::{self, Outcome, What};
use crate::store::Store;
use crate::{copies, extras, works, Problem, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings { /// Chats used in these days are left alone
    pub days: f64, /// Shrink old chats whenever the program starts
    pub auto: bool }
impl Default for Settings { fn default() -> Self { Self { days: 7.0, auto: false } } }
#[derive(Serialize, Clone, Default, Debug)]
pub struct Job { pub what: String, pub running: bool, pub stopping: bool, pub done: usize, pub of: usize, pub files: usize, pub before: u64, pub after: u64, pub added: u64, pub left: usize, pub failed: Vec<(PathBuf, Problem)>, pub error: Option<Problem> }
pub struct App { pub places: Places, looks: Mutex<Looks>, job: Mutex<Job>, stop: AtomicBool }
fn ask<T: serde::de::DeserializeOwned>(v: &Value, k: &str) -> Result<T> { serde_json::from_value(v[k].clone()).map_err(|_| Problem::new(format!("“{k}” is missing or wrong."), format!("缺少“{k}”或格式不对。"))) }

impl App {
    /// Half-made files of a run that was cut off. The chats beside them are untouched.
    fn tidy(places: &Places) {
        for root in std::iter::once(&places.claude).chain(&places.codex) {
            for e in walkdir::WalkDir::new(root).into_iter().flatten() {
                let old = || e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() > 3600);
                if e.file_type().is_file() && e.file_name().to_str().is_some_and(|n| n.starts_with('.') && n.ends_with(".slimsmith")) && old() { let _ = std::fs::remove_file(e.path()); }
            }
        }
    }
    pub fn new(places: Places) -> Arc<Self> { Self::tidy(&places); let looks = Mutex::new(Looks::load(&places)); Arc::new(Self { places, looks, job: Default::default(), stop: AtomicBool::new(false) }) }
    pub fn store(&self) -> Store { Store::new(&self.places.own) }
    pub fn settings(&self) -> Settings { std::fs::read(self.places.own.join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    pub fn chats(&self) -> Vec<Chat> { chats::list(&self.places, &self.looks.lock().unwrap()) }
    pub fn job(&self) -> Job { self.job.lock().unwrap().clone() }

    /// Only files that are chats of the known tools are ever touched
    fn known(&self, want: Vec<PathBuf>) -> Vec<PathBuf> { let all: HashSet<PathBuf> = chats::files(&self.places).into_iter().map(|x| x.0).collect(); want.into_iter().filter(|p| all.contains(p)).collect() }
    fn begin(self: &Arc<Self>, name: &str, of: usize, work: impl FnOnce(&App) + Send + 'static) -> Result<()> {
        let mut j = self.job.lock().unwrap();
        if j.running { return Err(Problem::new("Something is still being done. Wait for it or stop it.", "上一个任务还没完成，请等它结束或先停止。")); }
        *j = Job { what: name.into(), running: true, of, ..Default::default() };
        self.stop.store(false, Ordering::Relaxed);
        let me = self.clone();
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&me)));
            let mut j = me.job.lock().unwrap_or_else(|e| e.into_inner());
            j.running = false;
            if r.is_err() { j.error = Some(Problem::new("The program made a mistake and stopped. No chat was damaged.", "程序出错停下了，聊天没有受损。")); }
        });
        Ok(())
    }
    pub fn start(self: &Arc<Self>, what: What, files: Vec<PathBuf>, days: f64) -> Result<()> {
        let files = self.known(files);
        self.begin(if what == What::Shrink { "shrink" } else { "restore" }, files.len(), move |a| {
            slim::run(what, files, days, &a.store(), &a.stop, &|n, _, o| {
                let mut j = a.job.lock().unwrap();
                j.done = j.done.max(n);
                match o { Outcome::Done(d) => { j.files += 1; j.before += d.before; j.after += d.after; j.added += d.added; } Outcome::Left { .. } => j.left += 1, Outcome::Failed { path, why } => j.failed.push((path.clone(), why.clone())) }
            });
        })
    }
    /// Looks into the chats that are not slim yet, to say what shrinking would save
    pub fn look(self: &Arc<Self>) -> Result<()> {
        let l: Vec<Chat> = self.chats().into_iter().filter(|c| !c.slim && c.guess.is_none()).collect();
        self.begin("look", l.len(), move |a| {
            chats::many(&l, |c| {
                if a.stop.load(Ordering::Relaxed) { return; }
                if let Ok(g) = slim::look(&c.path) { a.looks.lock().unwrap().put(c.path.clone(), c.size, c.modified, (g.unique + g.rest / 10 * 3).min(c.disk)); }
                a.job.lock().unwrap().done += 1;
            });
            a.looks.lock().unwrap().save(&a.places);
        })
    }
    /// Copies of projects to the bin, each looked at again right before. Without `sure` only those with nothing of their own.
    pub fn clear_copies(self: &Arc<Self>, l: Vec<PathBuf>, sure: bool) -> Result<()> {
        let days = self.settings().days;
        self.begin("copies", l.len(), move |a| {
            let chats = a.chats();
            for p in l {
                if a.stop.load(Ordering::Relaxed) { break; }
                let why = match copies::again(&a.places, &chats, &p) {
                    None => Some(Problem::new("It is not there any more, or not a copy that belongs to a project.", "它已经不在了，或不是某个项目的副本。")),
                    Some(c) if c.busy || c.locked || c.holds => Some(Problem::new("It is in use, locked, or holds another copy.", "它正在使用、被锁定，或里面还有另一个副本。")),
                    Some(c) if !sure && (!c.spare() || (crate::store::now() as f64 - c.modified as f64) < days * 86400.0) => Some(Problem::new("Something in it has changed since, so it stays.", "里面有了新的变化，所以保留。")),
                    Some(c) => match works::to_bin(&a.places, &p) { Ok(()) => { let mut j = a.job.lock().unwrap(); j.files += 1; j.before += c.disk; None } Err(e) => Some(e) },
                };
                let mut j = a.job.lock().unwrap();
                j.done += 1;
                if let Some(w) = why { j.failed.push((p, w)); }
            }
        })
    }
    pub fn call(self: &Arc<Self>, name: &str, v: &Value) -> Result<Value> {
        Ok(match name {
            "state" => { let (count, bytes) = self.store().size(); json!({ "chats": self.chats(), "pictures": { "count": count, "size": bytes, "path": self.store().pictures() }, "free": slim::space(self.places.claude.ancestors().find(|p| p.exists()).unwrap_or(&self.places.own)), "settings": self.settings(), "version": env!("CARGO_PKG_VERSION"), "job": self.job(), "works_path": self.places.works() }) }
            "job" => json!(self.job()),
            "look" => { self.look()?; Value::Null }
            "shrink" => { self.start(What::Shrink, ask(v, "files")?, self.settings().days)?; Value::Null }
            "restore" => { self.start(What::Restore, ask(v, "files")?, 0.0)?; Value::Null }
            "stop" => { self.stop.store(true, Ordering::Relaxed); let mut j = self.job.lock().unwrap(); j.stopping = j.running; Value::Null }
            "settings" => { let mut s: Settings = ask(v, "settings")?; s.days = s.days.clamp(1.0, 3650.0); std::fs::create_dir_all(&self.places.own)?; std::fs::write(self.places.own.join("settings.json"), serde_json::to_vec(&s).unwrap())?; json!(s) }
            "works" => json!(works::list(&self.places)),
            "copies" => json!(copies::list(&self.places, &self.chats()).into_iter().map(|c| { let spare = c.spare(); let mut j = json!(c); j["spare"] = json!(spare); j["changed_count"] = json!(c.changed.len()); j["ignored_count"] = json!(c.ignored.len()); j["changed"] = json!(c.changed.iter().take(40).collect::<Vec<_>>()); j["ignored"] = json!(c.ignored.iter().take(40).collect::<Vec<_>>()); j }).collect::<Vec<_>>()),
            "clear_copies" => { self.clear_copies(ask(v, "paths")?, v["sure"].as_bool().unwrap_or(false))?; Value::Null }
            "extras" => json!(extras::list(&self.places, &self.chats(), self.settings().days)),
            "clear_extra" => json!(extras::clear(&self.places, &self.chats(), self.settings().days, &ask::<String>(v, "key")?, &ask::<PathBuf>(v, "path")?)?),
            // How many pictures no chat needs any more; with `clear` they go to the bin, looked at anew
            "unused" => {
                if self.job().running { return Err(Problem::new("Something is still being done. Wait for it or stop it.", "上一个任务还没完成，请等它结束或先停止。")); }
                let l = slim::unused(&self.places, self.settings().days.max(1.0))?;
                let size: u64 = l.iter().map(|p| crate::compress::on_disk(p)).sum();
                if v["clear"].as_bool() == Some(true) && !l.is_empty() {
                    // Together in one folder, so that the bin does not fill with single pictures
                    let to = self.places.own.join(format!("unused pictures {}", crate::store::now()));
                    std::fs::create_dir_all(&to)?;
                    for p in &l { std::fs::rename(p, to.join(p.file_name().unwrap()))?; }
                    works::to_bin(&self.places, &to)?;
                }
                json!({ "count": l.len(), "disk": size })
            }
            "bin" => {
                let p: PathBuf = ask(v, "path")?;
                if !works::may(&self.places, &p) { return Err(Problem::new("This folder is not one that Slimsmith may remove.", "这个文件夹不在 Slimsmith 可以移除的范围内。")); }
                works::to_bin(&self.places, &p)?;
                Value::Null
            }
            "pictures" => { let l = self.known(vec![ask(v, "path")?]); match l.first() { Some(p) => json!(slim::pictures_of(p, &self.store())?), None => return Err(Problem::new("No such chat.", "找不到这个聊天。")) } }
            _ => return Err(Problem::new(format!("Unknown: {name}"), format!("未知操作：{name}"))),
        })
    }
    /// Chats that are old enough and not slim yet
    pub fn due(&self, days: f64) -> Vec<Chat> { let now = crate::store::now() as f64; self.chats().into_iter().filter(|c| !c.slim && now - c.modified as f64 >= days * 86400.0).collect() }
}
