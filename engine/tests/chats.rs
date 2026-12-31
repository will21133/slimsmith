use base64::{engine::general_purpose::STANDARD, Engine};
use engine::{app::App, compress::on_disk, mcp, places::Places, slim, store::Store};
use serde_json::{json, Value};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Bytes that look like a picture and do not compress
fn picture(seed: u64, n: usize, png: bool) -> Vec<u8> {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut b = if png { b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec() } else { b"\xff\xd8\xff\xe0\0\x10JFIF".to_vec() };
    while b.len() < n { x ^= x << 13; x ^= x >> 7; x ^= x << 17; b.extend(x.to_le_bytes()); }
    b
}
fn b64(b: &[u8]) -> String { STANDARD.encode(b) }
struct Home(tempfile::TempDir);
impl Home {
    fn new() -> Self { Self(tempfile::tempdir().unwrap()) }
    fn places(&self) -> Places { let mut p = Places::under(self.0.path()); p.bin = Some(self.0.path().join("Bin")); p }
    fn works(&self) -> PathBuf { self.places().works()[0].clone() }
    fn chat(&self, name: &str) -> (PathBuf, Vec<u8>) {
        let p = self.places().claude.join("-work-app").join(name);
        let mut t = String::new();
        t += &format!("{}\n", json!({ "type": "user", "cwd": "/work/app", "message": { "role": "user", "content": "Fix the menu, please" } }));
        for i in 0..6u64 {
            let (a, j) = (b64(&picture(i, 90_000 + i as usize, true)), b64(&picture(100 + i, 40_001, false)));
            t += &format!("{}\n", json!({ "message": { "role": "user", "content": [{ "type": "tool_result", "content": [{ "type": "image", "source": { "type": "base64", "data": a, "media_type": "image/png" } }] }] }, "toolUseResult": { "file": { "base64": a } } }));
            t += &format!("{}\n", json!({ "payload": { "output": [{ "image_url": format!("data:image/jpeg;base64,{j}") }] }, "said": "看这张图 — ".repeat(300) }));
        }
        // Not pictures of their own: cut off, inside a sentence, letters that can be written another way
        t += &format!("{}\n", json!({ "a": format!("{}… cut", b64(&picture(7, 9000, true))), "b": format!("see {}", b64(&picture(8, 9000, true))), "c": format!("{}h==", &b64(&picture(9, 9000, true))[..11996]) }));
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, &t).unwrap();
        old(&p, 40);
        (p, t.into_bytes())
    }
}
fn old(p: &Path, days: u64) { OpenOptions::new().write(true).open(p).unwrap().set_modified(SystemTime::now() - Duration::from_secs(days * 86400)).unwrap(); }
fn store(h: &Home) -> Store { Store::new(&h.places().own) }

#[test]
fn a_chat_becomes_small_and_comes_back_byte_for_byte() {
    let h = Home::new();
    let (p, was) = h.chat("a.jsonl");
    let (date, disk) = (fs::metadata(&p).unwrap().modified().unwrap(), on_disk(&p));
    let d = slim::shrink(&p, &store(&h)).unwrap();
    assert_eq!(d.pictures, 18);
    // Each picture once, although every PNG was there twice
    assert_eq!(store(&h).size().0, 12);
    let now = fs::read(&p).unwrap();
    assert_eq!(now.len(), was.len(), "positions in the file stay");
    assert!(on_disk(&p) * 4 < disk, "{} of {disk}", on_disk(&p));
    assert_eq!(on_disk(&p), d.after);
    assert_eq!(fs::metadata(&p).unwrap().modified().unwrap(), date);
    for (a, b) in was.split(|b| *b == b'\n').zip(now.split(|b| *b == b'\n')) { assert_eq!(a.len(), b.len()); if !b.is_empty() { serde_json::from_slice::<Value>(b).unwrap(); } }
    // Nothing left over beside it, and a second time changes nothing
    assert_eq!(fs::read_dir(p.parent().unwrap()).unwrap().count(), 1);
    assert!(slim::shrink(&p, &store(&h)).unwrap_err().0);
    assert_eq!(slim::pictures_of(&p, &store(&h)).unwrap().len(), 12);
    slim::restore(&p, &store(&h), &store(&h).entries()).unwrap();
    assert!(fs::read(&p).unwrap() == was);
    assert_eq!(fs::metadata(&p).unwrap().modified().unwrap(), date);
}
#[test]
fn a_slim_chat_can_go_on_and_still_comes_back() {
    let h = Home::new();
    let (p, mut was) = h.chat("a.jsonl");
    slim::shrink(&p, &store(&h)).unwrap();
    // The tool writes on
    let more = b"{\"message\":{\"role\":\"assistant\",\"content\":\"Done\"}}\n";
    OpenOptions::new().append(true).open(&p).unwrap().write_all(more).unwrap();
    was.extend(more);
    // Shrinking again takes only the new picture out, and restoring brings all of them back
    let next = format!("{}\n", json!({ "data": b64(&picture(55, 200_000, true)) }));
    OpenOptions::new().append(true).open(&p).unwrap().write_all(next.as_bytes()).unwrap();
    was.extend(next.as_bytes());
    assert_eq!(slim::shrink(&p, &store(&h)).unwrap().pictures, 1);
    slim::restore(&p, &store(&h), &store(&h).entries()).unwrap();
    assert!(fs::read(&p).unwrap() == was);
    // Or writes the lines anew, without the blanks
    slim::shrink(&p, &store(&h)).unwrap();
    let anew: Vec<String> = String::from_utf8(fs::read(&p).unwrap()).unwrap().lines().map(|l| serde_json::from_str::<Value>(l).unwrap().to_string()).collect();
    fs::write(&p, anew.join("\n") + "\n").unwrap();
    slim::restore(&p, &store(&h), &store(&h).entries()).unwrap();
    let back = fs::read_to_string(&p).unwrap();
    for (a, b) in std::str::from_utf8(&was).unwrap().lines().zip(back.lines()) { assert!(serde_json::from_str::<Value>(a).unwrap() == serde_json::from_str::<Value>(b).unwrap()); }
}
#[test]
fn without_its_pictures_a_chat_is_left_as_it_is() {
    let h = Home::new();
    let (p, _) = h.chat("a.jsonl");
    slim::shrink(&p, &store(&h)).unwrap();
    let small = fs::read(&p).unwrap();
    let pic = slim::pictures_of(&p, &store(&h)).unwrap()[3].clone();
    let good = fs::read(&pic).unwrap();
    // Damaged, then gone
    fs::write(&pic, b"broken").unwrap();
    assert!(slim::restore(&p, &store(&h), &[]).unwrap_err().en.contains("1 pictures"));
    fs::remove_file(&pic).unwrap();
    assert!(slim::restore(&p, &store(&h), &[]).is_err());
    assert!(fs::read(&p).unwrap() == small);
    fs::write(&pic, good).unwrap();
    slim::restore(&p, &store(&h), &store(&h).entries()).unwrap();
}
#[test]
fn what_is_not_to_be_touched_is_not_touched() {
    let h = Home::new();
    let (p, was) = h.chat("a.jsonl");
    let (q, _) = h.chat("b.jsonl");
    old(&q, 3);
    let stray = h.0.path().join("other.jsonl");
    fs::write(&stray, &was).unwrap();
    let a = App::new(h.places());
    let go = |name: &str, files: Vec<&PathBuf>| { a.call(name, &json!({ "files": files })).unwrap(); while a.job().running { std::thread::sleep(Duration::from_millis(20)); } a.job() };
    let j = go("shrink", vec![&p, &q, &stray]);
    assert_eq!((j.of, j.files, j.left, j.failed.len()), (2, 1, 1, 0), "{j:?}");
    assert!(fs::read(&stray).unwrap() == was);
    let l = a.chats();
    assert_eq!(l.iter().map(|c| c.slim).collect::<Vec<_>>(), [false, true]);
    assert_eq!((l[1].project.as_str(), l[1].title.as_str()), ("/work/app", "Fix the menu, please"));
    assert_eq!(l[1].was, l[0].disk);
    let j = go("restore", vec![&p]);
    assert_eq!(j.files, 1, "{j:?}");
    assert!(fs::read(&p).unwrap() == was);
    assert!(!a.chats()[1].slim);
    // Only session folders and parts that can be made again may go to the bin
    for x in [h.0.path().to_path_buf(), h.works(), h.places().claude.clone(), h.works().join("a/b/c/../../.."), p.clone()] { assert!(a.call("bin", &json!({ "path": x })).is_err()); }
}
#[test]
fn the_guess_is_near_the_truth() {
    let h = Home::new();
    let (p, _) = h.chat("a.jsonl");
    let a = App::new(h.places());
    a.look().unwrap();
    while a.job().running { std::thread::sleep(Duration::from_millis(20)); }
    let g = a.chats()[0].guess.unwrap() as f64;
    let d = slim::shrink(&p, &store(&h)).unwrap();
    let r = (d.after + d.added) as f64;
    assert!((g / r - 1.0).abs() < 0.2, "{g} {r}");
}
#[test]
fn session_folders_are_described() {
    let h = Home::new();
    let w = h.works().join("a/b/scratch-1");
    fs::create_dir_all(w.join("site/node_modules/x")).unwrap();
    fs::create_dir_all(w.join("site/.git")).unwrap();
    fs::create_dir_all(w.join("target")).unwrap();
    fs::write(w.join("site/package.json"), "{}").unwrap();
    fs::write(w.join("site/node_modules/x/big.js"), picture(1, 3 << 20, true)).unwrap();
    fs::write(w.join("target/mine.txt"), picture(2, 2 << 20, true)).unwrap();
    let a = App::new(h.places());
    let l = a.call("works", &Value::Null).unwrap();
    assert_eq!(l[0]["git"], true);
    // A folder that only happens to be called target is not build output
    assert_eq!(l[0]["again"].as_array().unwrap().len(), 1);
    assert!(a.call("bin", &json!({ "path": w.join("target") })).is_err());
}
#[test]
fn an_assistant_asks_shrinks_and_restores() {
    let h = Home::new();
    let (p, was) = h.chat("a.jsonl");
    let a = App::new(h.places());
    let say = |m: &str, params: Value| -> Value { serde_json::from_str(&mcp::answer(&a, &json!({ "jsonrpc": "2.0", "id": 1, "method": m, "params": params }).to_string()).unwrap()).unwrap() };
    let call = |n: &str, args: Value| -> (bool, String) { let r = say("tools/call", json!({ "name": n, "arguments": args })); (r["result"]["isError"] == true, r["result"]["content"][0]["text"].as_str().unwrap().to_string()) };
    assert_eq!(say("initialize", json!({ "protocolVersion": "2025-06-18" }))["result"]["serverInfo"]["name"], "slimsmith");
    assert!(mcp::answer(&a, "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}").is_none());
    for t in say("tools/list", json!({}))["result"]["tools"].as_array().unwrap() { assert!(t["description"].as_str().unwrap().len() > 40); }
    assert!(call("disk_usage", json!({})).1.contains("/work/app"));
    // Without a word it only looks
    assert!(call("shrink_old_chats", json!({})).1.contains("\"dry_run\": true"));
    assert!(fs::read(&p).unwrap() == was);
    assert!(call("shrink_old_chats", json!({ "dryrun": false })).0);
    let r = call("shrink_old_chats", json!({ "dry_run": false }));
    assert!(!r.0 && r.1.contains("\"chats\": 1"), "{}", r.1);
    assert!(call("chat_pictures", json!({ "path": p })).1.contains(".png"));
    assert!(call("restore_chats", json!({ "all": true })).1.contains("\"chats\": 1"));
    assert!(fs::read(&p).unwrap() == was);
    assert!(call("restore_chats", json!({})).0);
}
#[test]
fn pictures_of_deleted_chats_can_go_and_no_others() {
    let h = Home::new();
    let (p, q) = (h.places().claude.join("-work-app/a.jsonl"), h.places().claude.join("-work-app/b.jsonl"));
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    let line = |n: u64| format!("{}\n", json!({ "data": b64(&picture(n, 60_000, true)) }));
    // Picture 1 only in a, 2 in both, 3 only in b, 4 in a chat that Codex has packed
    fs::write(&p, line(1) + &line(2)).unwrap();
    fs::write(&q, line(2) + &line(3)).unwrap();
    let packed = h.places().codex[0].join("2026/c.jsonl");
    fs::create_dir_all(packed.parent().unwrap()).unwrap();
    fs::write(&packed, line(4)).unwrap();
    for x in [&p, &q, &packed] { old(x, 40); slim::shrink(x, &store(&h)).unwrap(); }
    let small = fs::read(&packed).unwrap();
    fs::write(packed.with_extension("jsonl.zst"), ruzstd::encoding::compress_to_vec(&small[..], ruzstd::encoding::CompressionLevel::Fastest)).unwrap();
    fs::remove_file(&packed).unwrap();
    let a = App::new(h.places());
    let ask = |clear: bool| a.call("unused", &json!({ "clear": clear }));
    assert_eq!(ask(false).unwrap()["count"], 0);
    fs::remove_file(&p).unwrap();
    // New pictures wait: their chat may be about to be exchanged
    assert_eq!(ask(false).unwrap()["count"], 0);
    for e in walkdir::WalkDir::new(store(&h).pictures()).into_iter().flatten().filter(|e| e.file_type().is_file()) { old(e.path(), 20); }
    assert_eq!(ask(false).unwrap()["count"], 1);
    assert_eq!(store(&h).size().0, 4);
    // A chat that cannot be read could need any of them
    let bad = packed.with_file_name("d.jsonl.zst");
    fs::write(&bad, b"not packed at all").unwrap();
    assert!(ask(true).is_err());
    assert_eq!(store(&h).size().0, 4);
    fs::remove_file(&bad).unwrap();
    assert_eq!(ask(true).unwrap()["count"], 1);
    assert_eq!(store(&h).size().0, 3);
    slim::restore(&q, &store(&h), &store(&h).entries()).unwrap();
    assert!(fs::read_to_string(&q).unwrap() == line(2) + &line(3));
}
