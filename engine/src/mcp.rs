//! For AI assistants (Model Context Protocol over standard input and output).
use crate::app::App;
use crate::slim::What;
use crate::{Problem, Result};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::Arc;

const SAYS: &str = "Slimsmith finds what AI coding tools (Claude Code, Codex) keep on this computer and shrinks old chats without losing anything: every screenshot is kept once in a picture folder, a small stand-in takes its place in the chat, and the system compresses the rest. Chats can still be opened and continued, and restore_chats brings back the original byte for byte. Start with disk_usage. Shrink or restore only when the person asked for it. A picture in a chat that reads “Old picture, moved to Slimsmith's picture folder” can be looked at with chat_pictures. Copies of projects and session folders may hold real work: Slimsmith lists them here but removes nothing for an assistant.";
fn tools() -> Value {
    let days = json!({ "type": "number", "minimum": 1, "description": "Leave chats alone that were used in the last … days. Default: the person's setting (7)" });
    let read = json!({ "readOnlyHint": true });
    json!([
        { "name": "disk_usage", "description": "How much space AI chats take, by tool and project, what is already slim, the free space on the disk, and other large things AI tools keep.", "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }, "annotations": read },
        { "name": "session_folders", "description": "Folders the Claude app made for sessions without a project, with size, age, whether they hold code history, and parts that can be made again (node_modules, build output). For the person to decide about in the Slimsmith window.", "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }, "annotations": read },
        { "name": "project_copies", "description": "Copies of projects that AI tools made for tasks (git worktrees), largest first: size, last use, branch, and what exists only there: uncommitted files, ignored files, commits on no branch. spare is true when nothing would be missed. Removing them is up to the person, in the Slimsmith window.", "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }, "annotations": read },
        { "name": "shrink_old_chats", "description": "Shrink chats that were not used recently. With dry_run (the default) it only says how many and how large; call again with dry_run false when the person agrees. Waits until it is done; reversible with restore_chats.", "inputSchema": { "type": "object", "properties": { "days": days, "dry_run": { "type": "boolean", "default": true } }, "additionalProperties": false } },
        { "name": "restore_chats", "description": "Bring chats back to the original files. Give the paths from find_chats, or all true.", "inputSchema": { "type": "object", "properties": { "paths": { "type": "array", "items": { "type": "string" } }, "all": { "type": "boolean" } }, "additionalProperties": false } },
        { "name": "find_chats", "description": "Chats whose folder, first request or file name contains a text; largest first.", "inputSchema": { "type": "object", "properties": { "text": { "type": "string" }, "limit": { "type": "integer", "minimum": 1, "maximum": 100, "default": 20 } }, "additionalProperties": false }, "annotations": read },
        { "name": "chat_pictures", "description": "The files of the pictures that were moved out of a slim chat, in their order, to open them.", "inputSchema": { "type": "object", "properties": { "path": { "type": "string" } }, "required": ["path"], "additionalProperties": false }, "annotations": read },
    ])
}
fn gb(n: u64) -> f64 { (n as f64 / 1e7).round() / 100.0 }
fn wait(a: &Arc<App>) -> Value {
    loop {
        std::thread::sleep(std::time::Duration::from_millis(100));
        let j = a.job();
        if !j.running { return json!({ "chats": j.files, "before_gb": gb(j.before), "after_gb": gb(j.after), "new_pictures_gb": gb(j.added), "left_alone": j.left, "failed": j.failed.iter().map(|f| json!({ "path": f.0, "why": f.1.en })).collect::<Vec<_>>(), "error": j.error.map(|e| e.en) }); }
    }
}
fn call(a: &Arc<App>, name: &str, v: &Value) -> Result<Value> {
    Ok(match name {
        "disk_usage" => {
            let (l, s) = (a.chats(), a.store().size());
            let mut by = std::collections::BTreeMap::<(String, String), (usize, u64, usize)>::new();
            for c in &l { let e = by.entry((format!("{:?}", c.tool), c.project.clone())).or_default(); e.0 += 1; e.1 += c.disk; e.2 += c.slim as usize; }
            let mut p: Vec<_> = by.into_iter().collect();
            p.sort_by_key(|x| std::cmp::Reverse(x.1 .1));
            let st = a.call("state", &Value::Null)?;
            json!({ "chats_gb": gb(l.iter().map(|c| c.disk).sum()), "chats": l.len(), "slim": l.iter().filter(|c| c.slim).count(), "picture_folder_gb": gb(s.1), "free_gb": st["free"].as_u64().map(gb), "largest_projects": p.iter().take(25).map(|((t, n), (k, d, m))| json!({ "tool": t, "project": n, "chats": k, "gb": gb(*d), "slim": m })).collect::<Vec<_>>(), "also_large": a.call("extras", &Value::Null)?.as_array().unwrap().iter().map(|o| json!({ "what": o["key"], "path": o["path"], "gb": gb(o["disk"].as_u64().unwrap_or(0)), "person_can_remove_in_window": !o["items"].as_array().is_none_or(|i| i.is_empty()) })).collect::<Vec<_>>() })
        }
        "project_copies" => json!(a.call("copies", &Value::Null)?.as_array().unwrap().iter().map(|c| { let mut c = c.clone(); let g = gb(c["disk"].as_u64().unwrap_or(0)); let o = c.as_object_mut().unwrap(); o.remove("disk"); o.insert("gb".into(), json!(g)); for k in ["changed", "ignored"] { if let Some(l) = o.get_mut(k).and_then(|l| l.as_array_mut()) { l.truncate(8); } } c }).collect::<Vec<_>>()),
        "session_folders" => a.call("works", &Value::Null)?,
        "shrink_old_chats" => {
            let days = v["days"].as_f64().unwrap_or(a.settings().days).max(1.0);
            let l = a.due(days);
            if v["dry_run"].as_bool().unwrap_or(true) { return Ok(json!({ "dry_run": true, "days": days, "chats": l.len(), "gb": gb(l.iter().map(|c| c.disk).sum()) })); }
            a.start(What::Shrink, l.into_iter().map(|c| c.path).collect(), days)?;
            wait(a)
        }
        "restore_chats" => {
            let l: Vec<PathBuf> = if v["all"].as_bool() == Some(true) { a.chats().into_iter().filter(|c| c.slim).map(|c| c.path).collect() } else { serde_json::from_value(v["paths"].clone()).unwrap_or_default() };
            if l.is_empty() { return Err(Problem::new("No chats given, or none is slim.", "没有要还原的聊天。")); }
            a.start(What::Restore, l, 0.0)?;
            wait(a)
        }
        "find_chats" => { let t = v["text"].as_str().unwrap_or("").to_lowercase(); let n = v["limit"].as_u64().unwrap_or(20).min(100) as usize; json!(a.chats().into_iter().filter(|c| format!("{} {} {}", c.project, c.title, c.path.display()).to_lowercase().contains(&t)).take(n).collect::<Vec<_>>()) }
        "chat_pictures" => a.call("pictures", v)?,
        _ => return Err(Problem::new(format!("Unknown tool {name}."), "未知工具。")),
    })
}
/// One line in, at most one line out
pub fn answer(a: &Arc<App>, line: &str) -> Option<String> {
    let q: Value = match serde_json::from_str(line) { Ok(q) => q, Err(_) => return Some(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "Not JSON" } }).to_string()) };
    let id = q.get("id")?.clone();
    let r = match q["method"].as_str().unwrap_or("") {
        "initialize" => json!({ "protocolVersion": q["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"), "capabilities": { "tools": {} }, "serverInfo": { "name": "slimsmith", "version": env!("CARGO_PKG_VERSION") }, "instructions": SAYS }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools() }),
        "tools/call" => {
            let (name, args) = (q["params"]["name"].as_str().unwrap_or(""), &q["params"]["arguments"]);
            // A misspelt option is refused, not ignored
            let odd = tools().as_array().unwrap().iter().find(|t| t["name"] == name).and_then(|t| args.as_object()?.keys().find(|k| t["inputSchema"]["properties"].get(k.as_str()).is_none()).cloned());
            let r = match odd { Some(k) => Err(Problem::new(format!("{name} has no option “{k}”."), "")), None => call(a, name, args) };
            match r { Ok(v) => json!({ "content": [{ "type": "text", "text": serde_json::to_string_pretty(&v).unwrap() }] }), Err(e) => json!({ "isError": true, "content": [{ "type": "text", "text": e.en }] }) }
        }
        m => return Some(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("Unknown method {m}") } }).to_string()),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": r }).to_string())
}
pub fn serve(a: Arc<App>) {
    let (i, mut o) = (std::io::stdin(), std::io::stdout());
    for l in i.lock().lines().map_while(|l| l.ok()) { if l.trim().is_empty() { continue; } if let Some(r) = answer(&a, &l) { if writeln!(o, "{r}").and_then(|_| o.flush()).is_err() { break; } } }
}
