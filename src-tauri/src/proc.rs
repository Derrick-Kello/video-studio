//! Runs external programs (agents, ffmpeg, remotion, git) and streams their output to the UI.

use std::path::Path;
use std::process::Stdio;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::Command;

pub fn log(app: &AppHandle, line: impl Into<String>) {
    let _ = app.emit("log", line.into());
}

/// Rewrites one output line into zero or more log lines (used to make agent JSON events readable).
pub type LineMap = std::sync::Arc<dyn Fn(&str) -> Vec<String> + Send + Sync>;

fn pump(app: AppHandle, stream: impl AsyncRead + Unpin + Send + 'static, map: Option<LineMap>) -> tauri::async_runtime::JoinHandle<()> {
    tauri::async_runtime::spawn(async move {
        let mut lines = BufReader::new(stream).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            match &map {
                Some(map) => map(&line).into_iter().for_each(|l| log(&app, l)),
                None => log(&app, line),
            }
        }
    })
}

/// Runs `program args` in `cwd`, streaming stdout and stderr as "log" events. Errors on non-zero exit.
pub async fn run(app: &AppHandle, program: &str, args: &[String], cwd: &Path, envs: &[(&str, &str)]) -> Result<(), String> {
    log(app, format!("$ {program} {}", args.join(" ")));
    spawn(app, program, args, cwd, envs, None).await
}

/// Like `run`, but each output line goes through `map` first, and the command line itself is not echoed.
pub async fn run_mapped(app: &AppHandle, program: &str, args: &[String], cwd: &Path, envs: &[(&str, &str)], map: LineMap) -> Result<(), String> {
    spawn(app, program, args, cwd, envs, Some(map)).await
}

async fn spawn(app: &AppHandle, program: &str, args: &[String], cwd: &Path, envs: &[(&str, &str)], map: Option<LineMap>) -> Result<(), String> {
    let mut child = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .envs(envs.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("could not start {program}: {e}"))?;
    let out = pump(app.clone(), child.stdout.take().unwrap(), map.clone());
    let err = pump(app.clone(), child.stderr.take().unwrap(), map);
    let status = child.wait().await.map_err(|e| e.to_string())?;
    let _ = tokio::join!(out, err);
    if status.success() {
        Ok(())
    } else {
        Err(format!("{program} exited with {status}"))
    }
}

const EXTS: &[&str] = if cfg!(windows) { &[".exe", ".cmd", ".bat"] } else { &[""] };

/// Finds an executable on PATH, like `which`.
pub fn which(name: &str) -> Option<String> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).find_map(|dir| which_in(&dir, name))
}

/// Finds an executable in one folder, adding Windows' extensions there.
pub fn which_in(dir: &Path, name: &str) -> Option<String> {
    EXTS.iter().map(|ext| dir.join(format!("{name}{ext}"))).find(|p| p.is_file()).map(|p| p.to_string_lossy().into_owned())
}

/// GUI apps on macOS and Linux start without the user's shell PATH, so CLIs like `claude` are invisible.
/// Call once at startup, before any threads exist.
pub fn inherit_shell_path() {
    // Launched via `npm run`/`npx`, npm exports npm_config_* vars that break npm installs in the studio.
    for (key, _) in std::env::vars_os() {
        // CLAUDE_CONFIG_DIR leaks in from whatever launched us; "Default" must mean the plain ~/.claude login.
        let k = key.to_string_lossy().to_ascii_lowercase();
        if k.starts_with("npm_config_") || k == "claude_config_dir" {
            std::env::remove_var(key);
        }
    }
    if cfg!(windows) {
        return;
    }
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
    let Ok(out) = std::process::Command::new(shell)
        .args(["-ilc", "printf '__PATH__%s' \"$PATH\""])
        .stdin(Stdio::null())
        .output()
    else {
        return;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    if let Some(path) = text.rsplit("__PATH__").next().filter(|p| !p.is_empty() && text.contains("__PATH__")) {
        std::env::set_var("PATH", path.trim());
    }
}
