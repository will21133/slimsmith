//! For development only: the engine from the command line, on the folder in SLIMSMITH_HOME.
use engine::{chats, places::Places, slim::{self, Outcome, What}, store::Store, works};
use std::sync::atomic::AtomicBool;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if std::env::var_os("SLIMSMITH_HOME").is_none() { eprintln!("Set SLIMSMITH_HOME to a folder with copies."); std::process::exit(2); }
    let (p, t) = (Places::find(), std::time::Instant::now());
    let store = Store::new(&p.own);
    let gb = |n: u64| n as f64 / 1e9;
    match a.first().map(String::as_str) {
        Some("list") => {
            let l = chats::list(&p, &Default::default());
            println!("{} chats, {:.2} GB on disk, {} slim, {} with title, {} with folder, {:?}", l.len(), gb(l.iter().map(|c| c.disk).sum()), l.iter().filter(|c| c.slim).count(), l.iter().filter(|c| !c.title.is_empty()).count(), l.iter().filter(|c| c.project.contains(['/', '\\'])).count(), t.elapsed());
        }
        Some("look") => {
            let f = chats::files(&p);
            let g = chats::many(&f, |x| slim::look(&x.0).unwrap_or_default());
            println!("pictures {:.2} unique {:.2} rest {:.2} GB, {:?}", gb(g.iter().map(|x| x.pictures).sum()), gb(g.iter().map(|x| x.unique).sum()), gb(g.iter().map(|x| x.rest).sum()), t.elapsed());
        }
        Some(w @ ("shrink" | "restore")) => {
            let f: Vec<_> = chats::files(&p).into_iter().map(|x| x.0).collect();
            let o = slim::run(if w == "shrink" { What::Shrink } else { What::Restore }, f, 0.0, &store, &AtomicBool::new(false), &|_, _, _| {});
            let (mut b, mut e, mut n, mut pics, mut why) = (0, 0, 0, 0, std::collections::BTreeMap::new());
            for x in &o { match x { Outcome::Done(d) => { b += d.before; e += d.after; n += 1; pics += d.pictures; } Outcome::Left { why: w, .. } => *why.entry(format!("left: {}", w.en)).or_insert(0) += 1, Outcome::Failed { why: w, .. } => *why.entry(format!("FAILED: {}", w.en)).or_insert(0) += 1 } }
            let (k, s) = store.size();
            println!("{w}: {n} files {:.2} -> {:.2} GB, {pics} pictures; folder {k} pictures {:.2} GB; {why:?}; {:?}", gb(b), gb(e), gb(s), t.elapsed());
        }
        Some("works") => for w in works::list(&p) { println!("{:.2} GB {} files git={} again={:.2} {:?}", gb(w.disk), w.files, w.git, gb(w.again.iter().map(|x| x.1).sum()), w.path.file_name()); },
        // The window in a browser: `serve <port> <dist>`
        Some("serve") => {
            use std::io::{BufRead, BufReader, Read, Write};
            let (app, dist) = (engine::app::App::new(p), std::path::PathBuf::from(&a[2]));
            for s in std::net::TcpListener::bind(("127.0.0.1", a[1].parse::<u16>().unwrap())).unwrap().incoming().flatten() {
                let (app, dist) = (app.clone(), dist.clone());
                std::thread::spawn(move || {
                    let mut r = BufReader::new(s);
                    let (mut first, mut n) = (String::new(), 0);
                    let _ = r.read_line(&mut first);
                    loop { let mut l = String::new(); if r.read_line(&mut l).unwrap_or(0) < 3 { break; } if let Some(v) = l.to_lowercase().strip_prefix("content-length:") { n = v.trim().parse().unwrap_or(0); } }
                    let mut b = vec![0; n];
                    let _ = r.read_exact(&mut b);
                    let path = first.split(' ').nth(1).unwrap_or("/").to_string();
                    let (code, kind, body) = if path == "/call" {
                        let q: serde_json::Value = serde_json::from_slice(&b).unwrap_or_default();
                        match app.call(q["name"].as_str().unwrap_or(""), &q["args"]) { Ok(v) => (200, "application/json", v.to_string().into_bytes()), Err(e) => (400, "application/json", serde_json::to_vec(&e).unwrap()) }
                    } else {
                        let f = if path == "/" { "index.html" } else { path.trim_start_matches('/') };
                        match std::fs::read(dist.join(f)) { Ok(b) => (200, if f.ends_with("js") { "text/javascript" } else if f.ends_with("css") { "text/css" } else { "text/html" }, b), Err(_) => (404, "text/plain", vec![]) }
                    };
                    let mut s = r.into_inner();
                    let _ = write!(s, "HTTP/1.1 {code} -\r\nContent-Type: {kind}; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                    let _ = s.write_all(&body);
                });
            }
        }
        Some("copies") => { let l = engine::copies::list(&p, &chats::list(&p, &Default::default())); for c in &l { println!("{:.2} GB spare={} changed={} ignored={} loose={} busy={} by={} {} days", gb(c.disk), c.spare(), c.changed.len(), c.ignored.len(), c.loose, c.busy, c.by, (engine::store::now() - c.modified) / 86400); } println!("{} copies, {:.1} GB, spare {:.1} GB, {:?}", l.len(), gb(l.iter().map(|c| c.disk).sum()), gb(l.iter().filter(|c| c.spare()).map(|c| c.disk).sum()), t.elapsed()); }
        Some("extras") => for e in engine::extras::list(&p, &chats::list(&p, &Default::default()), 7.0) { println!("{:.2} GB {} items={} close={:?}", gb(e.disk), e.key, e.items.len(), e.close); },
        Some("mcp") => engine::mcp::serve(engine::app::App::new(p)),
        _ => eprintln!("list | look | shrink | restore | works"),
    }
}
