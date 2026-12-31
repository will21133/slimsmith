#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! The window. Started with `mcp` it has none and answers an AI assistant instead.
use engine::{app::App, mcp, places::Places, Problem};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{Manager, State, WebviewUrl, WebviewWindowBuilder};

#[tauri::command(async)]
fn call(app: State<Arc<App>>, name: String, args: Value) -> Result<Value, Problem> { app.call(&name, &args) }
#[tauri::command(async)]
fn show(path: PathBuf) -> Result<(), Problem> { tauri_plugin_opener::reveal_item_in_dir(&path).map_err(|e| Problem::new(format!("The folder could not be opened: {e}"), format!("无法打开文件夹：{e}"))) }
#[tauri::command]
fn program() -> String { std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default() }
/// Result of the self-test of an installed program: goes to the file named in SLIMSMITH_SELFTEST
#[tauri::command]
fn tested(app: tauri::AppHandle, result: Value) { if let Some(p) = std::env::var_os("SLIMSMITH_SELFTEST") { let _ = std::fs::write(p, result.to_string()); app.exit(0); } }

fn main() {
    let core = App::new(Places::find());
    if std::env::args().nth(1).as_deref() == Some("mcp") { return mcp::serve(core); }
    let test = std::env::var_os("SLIMSMITH_SELFTEST").is_some();
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(core)
        .invoke_handler(tauri::generate_handler![call, show, program, tested])
        .setup(move |app| {
            let w = WebviewWindowBuilder::new(app, "main", WebviewUrl::default()).title("Slimsmith").inner_size(1120.0, 780.0).min_inner_size(640.0, 480.0).visible(!test);
            if test { w.initialization_script("window.__selftest = true").build()?; } else { w.build()?; }
            Ok(())
        })
        .on_window_event(|w, e| if let tauri::WindowEvent::Destroyed = e { w.app_handle().exit(0) })
        .run(tauri::generate_context!())
        .expect("the window could not be opened");
}
