//! Where the AI tools keep their files.
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Tool { Claude, Codex }

#[derive(Clone, Debug)]
pub struct Places {
    pub claude: PathBuf,
    pub codex: Vec<PathBuf>,
    /// Data of the Claude app; on Windows the Store version keeps it elsewhere
    pub claude_app: Vec<PathBuf>,
    pub home: PathBuf,
    /// In a trial folder things go here instead of the bin of the computer
    pub bin: Option<PathBuf>,
    /// Pictures and the log of this program
    pub own: PathBuf,
}
fn var(k: &str) -> Option<PathBuf> { std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from) }
impl Places {
    /// `SLIMSMITH_HOME` puts another folder in the place of the user's, to try things on copies.
    pub fn find() -> Self {
        if let Some(h) = var("SLIMSMITH_HOME") { let mut p = Self::under(&h); p.bin = Some(h.join("Bin")); return p; }
        let home = var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default();
        let mut p = Self::under(&home);
        if let Some(c) = var("CLAUDE_CONFIG_DIR") { p.claude = c.join("projects"); }
        if let Some(c) = var("CODEX_HOME") { p.codex = vec![c.join("sessions"), c.join("archived_sessions")]; }
        p
    }
    pub fn under(home: &Path) -> Self {
        let apps = if cfg!(target_os = "macos") { home.join("Library/Application Support") } else if cfg!(windows) { home.join("AppData/Roaming") } else { home.join(".config") };
        let own = if cfg!(windows) { home.join("AppData/Local/Slimsmith") } else if cfg!(target_os = "macos") { apps.join("Slimsmith") } else { home.join(".local/share/slimsmith") };
        let mut claude_app = vec![apps.join("Claude")];
        if cfg!(windows) { claude_app.extend(std::fs::read_dir(home.join("AppData/Local/Packages")).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("Claude_")).map(|e| e.path().join("LocalCache/Roaming/Claude"))); }
        Self { claude: home.join(".claude/projects"), codex: vec![home.join(".codex/sessions"), home.join(".codex/archived_sessions")], claude_app, home: home.to_path_buf(), bin: None, own }
    }
    pub fn works(&self) -> Vec<PathBuf> { self.claude_app.iter().map(|a| a.join("scratch-workspaces")).collect() }
    pub fn tool_of(&self, p: &Path) -> Option<Tool> {
        if p.starts_with(&self.claude) { Some(Tool::Claude) } else if self.codex.iter().any(|c| p.starts_with(c)) { Some(Tool::Codex) } else { None }
    }
}
