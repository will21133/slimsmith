//! Shrinking a chat and putting it back. The original is replaced only after the new file has been turned
//! back into the original once, byte for byte.
use crate::compress::{on_disk, squeeze};
use crate::media::{self, Hash};
use crate::store::{now, sha, Entry, Store};
use crate::{Problem, Result};
use memmap2::Mmap;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File, FileTimes, Metadata};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::SystemTime;

#[derive(Debug, Clone, Serialize, Default)]
pub struct Done { pub path: PathBuf, pub before: u64, pub after: u64, pub pictures: u64, /** Bytes of pictures that were not in the folder yet */ pub added: u64 }
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "lowercase", tag = "kind")]
pub enum Outcome { Done(Done), /** Nothing to gain, or not to be touched now */ Left { path: PathBuf, why: Problem }, Failed { path: PathBuf, why: Problem } }

/// Writes to a file and remembers the fingerprint of what was written
struct Both<W: Write> { to: W, sum: Sha256 }
impl<W: Write> Write for Both<W> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { let n = self.to.write(b)?; self.sum.update(&b[..n]); Ok(n) }
    fn flush(&mut self) -> std::io::Result<()> { self.to.flush() }
}
fn blanks(to: &mut impl Write, mut n: usize) -> std::io::Result<()> {
    const B: [u8; 4096] = [b' '; 4096];
    while n > 0 { let k = n.min(B.len()); to.write_all(&B[..k])?; n -= k; }
    Ok(())
}
fn open(p: &Path) -> Result<(File, Option<Mmap>)> {
    let f = File::open(p)?;
    // SAFETY: the file is looked at again before it is replaced; a change in between makes the comparison fail
    let m = if f.metadata()?.len() > 0 { Some(unsafe { Mmap::map(&f)? }) } else { None };
    Ok((f, m))
}
fn bytes(m: &Option<Mmap>) -> &[u8] { m.as_deref().unwrap_or(&[]) }

/// Pictures out, stand-ins in
fn take_out(d: &[u8], store: &Store, to: &mut impl Write) -> Result<(u64, u64)> {
    let (mut at, mut pictures, mut added, mut seen) = (0, 0, 0, HashSet::new());
    for s in media::spots(d) {
        let text = &d[s.start..s.end];
        if text.len() < media::LEAST { continue; }
        let Some(b) = media::decode(text) else { continue };
        let h = sha(&b);
        if seen.insert(h) { if store.find(&h).is_none() { added += b.len() as u64; } store.keep(&b, &h, s.kind)?; }
        let small = media::stand_in(s.kind, &h);
        to.write_all(&d[at..s.start])?;
        to.write_all(small.as_bytes())?;
        to.write_all(b"\"")?;
        blanks(to, text.len() - small.len())?;
        at = s.end + 1;
        pictures += 1;
    }
    to.write_all(&d[at..])?;
    Ok((pictures, added))
}
/// Stand-ins out, pictures in. Returns how many came back, and which are missing.
fn put_back(d: &[u8], store: &Store, to: &mut impl Write) -> Result<(u64, Vec<Hash>)> {
    let (mut at, mut back, mut missing) = (0, 0, Vec::new());
    for s in media::spots(d) {
        let Some(h) = media::stands_for(&d[s.start..s.end], s.kind) else { continue };
        let b = match store.read(&h) { Ok(b) => b, Err(_) => { missing.push(h); continue; } };
        let text = media::encode(&b);
        to.write_all(&d[at..s.start])?;
        to.write_all(text.as_bytes())?;
        to.write_all(b"\"")?;
        // The blanks that filled the gap go. A program that wrote the line anew has dropped them already.
        let gap = text.len().saturating_sub(s.end - s.start);
        at = s.end + 1;
        at += d[at..].iter().take(gap).take_while(|b| **b == b' ').count();
        back += 1;
    }
    to.write_all(&d[at..])?;
    Ok((back, missing))
}
/// The pictures a chat stands in for, in their order
pub fn pictures_of(p: &Path, store: &Store) -> Result<Vec<PathBuf>> {
    let (_f, m) = open(p)?;
    let d = bytes(&m);
    let mut seen = HashSet::new();
    Ok(media::spots(d).iter().filter_map(|s| media::stands_for(&d[s.start..s.end], s.kind)).filter(|h| seen.insert(*h)).filter_map(|h| store.find(&h)).collect())
}

/// Pictures that no chat stands in for any more. The tools delete old chats by themselves; the pictures would stay for ever.
/// When a chat cannot be read nothing is said, because it could be the one that needs them.
pub fn unused(places: &crate::places::Places, days: f64) -> Result<Vec<PathBuf>> {
    let store = Store::new(&places.own);
    let all: Vec<PathBuf> = walkdir::WalkDir::new(store.pictures()).into_iter().flatten().filter(|e| e.file_type().is_file() && e.path().extension().is_some_and(|x| x == "png" || x == "jpg")).map(|e| e.into_path()).collect();
    if all.is_empty() { return Ok(vec![]); }
    let mut chats: Vec<PathBuf> = Vec::new();
    for root in std::iter::once(&places.claude).chain(&places.codex).filter(|r| r.exists()) {
        for e in walkdir::WalkDir::new(root) {
            let e = e.map_err(|_| left("Not all chats could be read, so nothing is called unused.", "有聊天读不出来，所以不判断哪些图片没用。"))?;
            let n = e.file_name().to_string_lossy().into_owned();
            // Codex packs old chats itself; a chat being written is a .jsonl too
            if e.file_type().is_file() && (n.ends_with(".jsonl") || n.ends_with(".jsonl.zst")) { chats.push(e.into_path()); }
        }
    }
    let used: Vec<Result<HashSet<String>>> = crate::chats::many(&chats, |p| {
        let (_f, m) = open(p)?;
        let unpacked;
        let d = if p.extension().is_some_and(|x| x == "zst") {
            let mut b = Vec::new();
            std::io::Read::read_to_end(&mut ruzstd::decoding::StreamingDecoder::new(bytes(&m)).map_err(|e| Problem::new(e.to_string(), e.to_string()))?, &mut b)?;
            unpacked = b;
            &unpacked[..]
        } else { bytes(&m) };
        Ok(media::spots(d).iter().filter_map(|s| media::stands_for(&d[s.start..s.end], s.kind)).map(|h| media::hex(&h)).collect())
    });
    let mut keep = HashSet::new();
    for u in used { keep.extend(u.map_err(|_| left("Not all chats could be read, so nothing is called unused.", "有聊天读不出来，所以不判断哪些图片没用。"))?); }
    // A picture put away a moment ago may belong to a chat that is just being exchanged
    let old = |p: &Path| fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs_f64() > days * 86400.0);
    Ok(all.into_iter().filter(|p| !p.file_stem().and_then(|s| s.to_str()).is_some_and(|s| keep.contains(s)) && old(p)).collect())
}

struct Tmp(PathBuf);
impl Drop for Tmp { fn drop(&mut self) { let _ = fs::remove_file(&self.0); } }
fn beside(p: &Path) -> Tmp {
    static N: AtomicUsize = AtomicUsize::new(0);
    Tmp(p.with_file_name(format!(".{}.{}-{}.slimsmith", p.file_name().unwrap_or_default().to_string_lossy(), std::process::id(), N.fetch_add(1, Ordering::Relaxed))))
}
fn same(a: &Metadata, b: &Metadata) -> bool { a.len() == b.len() && a.modified().ok() == b.modified().ok() }
fn dates(to: &Path, m: &Metadata) -> Result<()> {
    let mut t = FileTimes::new();
    if let Ok(x) = m.modified() { t = t.set_modified(x); }
    if let Ok(x) = m.accessed() { t = t.set_accessed(x); }
    #[cfg(target_os = "macos")]
    if let Ok(x) = m.created() { t = std::os::macos::fs::FileTimesExt::set_created(t, x); }
    #[cfg(windows)]
    if let Ok(x) = m.created() { t = std::os::windows::fs::FileTimesExt::set_created(t, x); }
    fs::set_permissions(to, m.permissions())?;
    // Setting dates needs the file open; on Windows opening it for writing would undo the compression
    #[cfg(windows)]
    let f = { use std::os::windows::fs::OpenOptionsExt; fs::OpenOptions::new().access_mode(0x0100 | 0x0080).open(to)? };
    #[cfg(not(windows))]
    let f = File::open(to)?;
    f.set_times(t)?;
    Ok(())
}
#[cfg(unix)]
fn links(m: &Metadata) -> u64 { std::os::unix::fs::MetadataExt::nlink(m) }
#[cfg(not(unix))]
fn links(_: &Metadata) -> u64 { 1 }
fn left(en: &str, zh: &str) -> Problem { Problem::new(en, zh) }
/// Whether another program has the file open; on the Mac this is asked once for all files (see `in_use`)
#[cfg(windows)]
fn free(p: &Path) -> bool { use std::os::windows::fs::OpenOptionsExt; fs::OpenOptions::new().read(true).share_mode(0).open(p).is_ok() }
#[cfg(not(windows))]
fn free(_: &Path) -> bool { true }

fn swap(tmp: &Path, p: &Path, first: &Metadata) -> Result<()> {
    if !same(first, &fs::metadata(p)?) || !free(p) { return Err(left("The chat was changed in the meantime.", "处理期间聊天有了新内容。")); }
    fs::rename(tmp, p)?;
    #[cfg(unix)]
    if let Some(d) = p.parent() { let _ = File::open(d).and_then(|d| d.sync_all()); }
    Ok(())
}

pub fn shrink(p: &Path, store: &Store) -> std::result::Result<Done, (bool, Problem)> {
    let no = |e: Problem| (false, e);
    let skip = |en: &str, zh: &str| (true, left(en, zh));
    let first = fs::symlink_metadata(p).map_err(|e| no(e.into()))?;
    if !first.is_file() || links(&first) > 1 { return Err(skip("Not a plain file.", "不是普通文件。")); }
    if first.len() == 0 { return Err(skip("Empty.", "空文件。")); }
    if !free(p) { return Err(skip("Another program is using the chat.", "聊天正被其他程序使用。")); }
    let before = on_disk(p);
    if space(p).is_some_and(|s| s < first.len() + (200 << 20)) { return Err(no(left("Too little free space to work safely.", "剩余空间太少，无法安全处理。"))); }
    let work = || -> std::result::Result<Done, (bool, Problem)> {
        let tmp = beside(p);
        let (_f, m) = open(p).map_err(no)?;
        let d = bytes(&m);
        if d.len() as u64 != first.len() { return Err(skip("The chat was changed in the meantime.", "处理期间聊天有了新内容。")); }
        // A chat that was slim and went on holds stand-ins already: the full text is what has to stay the same
        let has = media::spots(d).iter().any(|s| media::stands_for(&d[s.start..s.end], s.kind).is_some());
        if has && before < first.len() / 10 * 9 && !media::spots(d).iter().any(|s| s.end - s.start >= media::LEAST) { return Err(skip("Slim already.", "已经瘦过身。")); }
        let full = if has { let mut w = Both { to: std::io::sink(), sum: Sha256::new() }; put_back(d, store, &mut w).map_err(no)?; w.sum.finalize().into() } else { sha(d) };
        let mut out = Both { to: BufWriter::with_capacity(1 << 20, File::create(&tmp.0).map_err(|e| no(e.into()))?), sum: Sha256::new() };
        let (pictures, added) = take_out(d, store, &mut out).map_err(no)?;
        out.flush().map_err(|e| no(e.into()))?;
        let new: Hash = out.sum.finalize().into();
        out.to.into_inner().map_err(|e| no(e.into_error().into()))?.sync_all().map_err(|e| no(e.into()))?;
        // Turn it back once, with the pictures as they are on the disk
        let check = |at: &Path| -> Result<(Hash, Hash)> {
            let (_f, m) = open(at)?;
            let mut back = Both { to: std::io::sink(), sum: Sha256::new() };
            put_back(bytes(&m), store, &mut back)?;
            Ok((sha(bytes(&m)), back.sum.finalize().into()))
        };
        squeeze(&tmp.0).map_err(no)?;
        if check(&tmp.0).map_err(no)? != (new, full) { return Err(no(left("The check failed, the chat was left as it is.", "校验没有通过，聊天保持原样。"))); }
        let after = on_disk(&tmp.0);
        if after + added >= before - before / 20 { return Err(skip("Nothing to gain.", "没有可省的空间。")); }
        dates(&tmp.0, &first).map_err(no)?;
        drop((m, _f));
        // Noted before the exchange, so that no exchanged file is without its note
        store.note(&Entry { time: now(), path: p.to_path_buf(), before: media::hex(&full), after: media::hex(&new), disk_before: before, disk_after: after, pictures }).map_err(no)?;
        swap(&tmp.0, p, &first).map_err(|e| (true, e))?;
        Ok(Done { path: p.to_path_buf(), before, after, pictures, added })
    };
    work()
}

/// Puts the pictures back and takes the compression away
pub fn restore(p: &Path, store: &Store, log: &[Entry]) -> Result<Done> {
    let first = fs::symlink_metadata(p)?;
    if !first.is_file() { return Err(left("Not a plain file.", "不是普通文件。")); }
    if !free(p) { return Err(left("Another program is using the chat.", "聊天正被其他程序使用。")); }
    let before = on_disk(p);
    let tmp = beside(p);
    let (f, m) = open(p)?;
    let now_is = media::hex(&sha(bytes(&m)));
    let mut out = Both { to: BufWriter::with_capacity(1 << 20, File::create(&tmp.0)?), sum: Sha256::new() };
    let (pictures, missing) = put_back(bytes(&m), store, &mut out)?;
    out.flush()?;
    let is = media::hex(&out.sum.finalize());
    out.to.into_inner().map_err(|e| Problem::from(e.into_error()))?.sync_all()?;
    if !missing.is_empty() { return Err(Problem::new(format!("{} pictures of this chat are missing from the picture folder; the chat was left as it is.", missing.len()), format!("图片文件夹里缺少这个聊天的 {} 张图片，聊天保持原样。", missing.len()))); }
    // Nobody has written to it since: then it has to be the original again
    if let Some(e) = log.iter().rev().find(|e| e.after == now_is) { if e.before != is { return Err(left("The check failed, the chat was left as it is.", "校验没有通过，聊天保持原样。")); } }
    dates(&tmp.0, &first)?;
    drop((m, f));
    swap(&tmp.0, p, &first)?;
    Ok(Done { path: p.to_path_buf(), before, after: on_disk(p), pictures, added: 0 })
}

/// Files that some program has open
#[cfg(unix)]
pub fn in_use() -> HashSet<PathBuf> { lsof(&["-F", "n"]).split(|b| *b == b'\n').filter(|l| l.starts_with(b"n/")).map(|l| named(&l[1..])).collect() }
#[cfg(unix)]
pub fn lsof(args: &[&str]) -> Vec<u8> {
    std::process::Command::new(if cfg!(target_os = "macos") { "/usr/sbin/lsof" } else { "lsof" }).env("LC_ALL", "C").args(["-n", "-P", "-w"]).args(args).output().map(|o| o.stdout).unwrap_or_default()
}
/// lsof writes every byte that is not plain English as \xe5, and a backslash twice
#[cfg(unix)]
pub fn named(said: &[u8]) -> PathBuf {
    let (mut out, mut i) = (Vec::with_capacity(said.len()), 0);
    while i < said.len() {
        let hex = said.get(i + 2..i + 4).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok());
        match (said[i], said.get(i + 1), hex) {
            (b'\\', Some(b'x'), Some(h)) => { out.push(h); i += 4; }
            (b'\\', Some(b'\\'), _) => { out.push(b'\\'); i += 2; }
            (c, _, _) => { out.push(c); i += 1; }
        }
    }
    PathBuf::from(<std::ffi::OsString as std::os::unix::ffi::OsStringExt>::from_vec(out))
}
#[cfg(not(unix))]
pub fn in_use() -> HashSet<PathBuf> { HashSet::new() }

#[cfg(unix)]
pub fn space(p: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(p.as_os_str().as_bytes()).ok()?;
    let mut s = std::mem::MaybeUninit::<libc::statvfs>::zeroed();
    // SAFETY: a name that ends with zero and room for the answer
    if unsafe { libc::statvfs(c.as_ptr(), s.as_mut_ptr()) } != 0 { return None; }
    let s = unsafe { s.assume_init() };
    Some(s.f_bavail as u64 * s.f_frsize as u64)
}
#[cfg(windows)]
pub fn space(p: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" { fn GetDiskFreeSpaceExW(dir: *const u16, mine: *mut u64, all: *mut u64, free: *mut u64) -> i32; }
    let dir = if p.is_dir() { p } else { p.parent()? };
    let w: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
    let mut n = 0u64;
    // SAFETY: a name that ends with zero and room for the answer; the others may be null
    (unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut n, std::ptr::null_mut(), std::ptr::null_mut()) } != 0).then_some(n)
}

#[derive(Clone, Copy, PartialEq)]
pub enum What { Shrink, Restore }
/// Does many files on several threads. `say` hears of each one; `stop` ends after those in hand.
pub fn run(what: What, mut files: Vec<PathBuf>, days: f64, store: &Store, stop: &AtomicBool, say: &(dyn Fn(usize, usize, &Outcome) + Sync)) -> Vec<Outcome> {
    let log = if what == What::Restore { store.entries() } else { vec![] };
    let busy = in_use();
    files.sort_by_cached_key(|p| std::cmp::Reverse(fs::metadata(p).map(|m| m.len()).unwrap_or(0)));
    let (next, count, out) = (AtomicUsize::new(0), AtomicUsize::new(0), Mutex::new(Vec::new()));
    let n = std::thread::available_parallelism().map(|n| n.get() / 2).unwrap_or(2).clamp(1, 4);
    std::thread::scope(|s| {
        for _ in 0..n {
            s.spawn(|| while !stop.load(Ordering::Relaxed) {
                let Some(p) = files.get(next.fetch_add(1, Ordering::Relaxed)) else { break };
                let age = fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).map(|d| d.as_secs_f64() / 86400.0).unwrap_or(0.0);
                let o = if busy.contains(p) { Outcome::Left { path: p.clone(), why: left("Another program is using the chat.", "聊天正被其他程序使用。") } }
                    else if what == What::Shrink && age < days { Outcome::Left { path: p.clone(), why: left("Used recently.", "最近用过。") } }
                    else if what == What::Shrink { match shrink(p, store) { Ok(d) => Outcome::Done(d), Err((true, why)) => Outcome::Left { path: p.clone(), why }, Err((_, why)) => Outcome::Failed { path: p.clone(), why } } }
                    else { match restore(p, store, &log) { Ok(d) => Outcome::Done(d), Err(why) => Outcome::Failed { path: p.clone(), why } } };
                say(count.fetch_add(1, Ordering::Relaxed) + 1, files.len(), &o);
                out.lock().unwrap().push(o);
            });
        }
    });
    out.into_inner().unwrap()
}

/// What a chat would need after shrinking, from a quick look: pictures count once, text at the usual ratio
#[derive(Clone, Copy, Default, Debug)]
pub struct Guess { pub pictures: u64, pub unique: u64, pub rest: u64 }
pub fn look(p: &Path) -> Result<Guess> {
    let (_f, m) = open(p)?;
    let d = bytes(&m);
    let (mut g, mut seen) = (Guess::default(), HashMap::new());
    for s in media::spots(d) {
        let t = &d[s.start..s.end];
        if t.len() < media::LEAST { continue; }
        g.pictures += t.len() as u64;
        // Two pictures of the same length that agree in the middle are the same one
        let k = t.len() / 2;
        if seen.insert((t.len(), t[k..k + 48].to_vec(), t[k + k / 2..k + k / 2 + 48].to_vec()), ()).is_none() { g.unique += t.len() as u64 / 4 * 3; }
    }
    g.rest = d.len() as u64 - g.pictures;
    Ok(g)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[test]
    fn files_in_use_are_seen_whatever_their_name() {
        assert_eq!(named(br"/a/\xe5\xba\x97 b/c\\d"), PathBuf::from("/a/店 b/c\\d"));
        let d = tempfile::tempdir().unwrap();
        let p = std::fs::canonicalize(d.path()).unwrap().join("聊天 chat é.jsonl");
        let _open = File::create(&p).unwrap();
        assert!(in_use().contains(&p));
    }
}
