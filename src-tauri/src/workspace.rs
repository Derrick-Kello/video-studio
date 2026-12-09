//! The on-disk studio: a Remotion project at ~/VideoStudio with agent skills and a renders/ folder.

use crate::proc;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::AppHandle;

const TEMPLATE: &[(&str, &str)] = &[
    ("package.json", include_str!("../../studio-template/package.json")),
    ("tsconfig.json", include_str!("../../studio-template/tsconfig.json")),
    ("remotion.config.ts", include_str!("../../studio-template/remotion.config.ts")),
    ("src/index.ts", include_str!("../../studio-template/src/index.ts")),
    ("src/Root.tsx", include_str!("../../studio-template/src/Root.tsx")),
    ("src/Generated.tsx", include_str!("../../studio-template/src/Generated.tsx")),
    ("prompts/long-form.md", include_str!("../../studio-template/prompts/long-form.md")),
    ("prompts/short-form.md", include_str!("../../studio-template/prompts/short-form.md")),
    ("prompts/thumbnail.md", include_str!("../../studio-template/prompts/thumbnail.md")),
    ("prompts/series.md", include_str!("../../studio-template/prompts/series.md")),
    ("prompts/footage-edit.md", include_str!("../../studio-template/prompts/footage-edit.md")),
];

/// A prompt template ("long-form", "short-form", "thumbnail"). The user's edited copy in
/// ~/VideoStudio/prompts wins over the bundled one.
pub fn prompt(name: &str) -> String {
    let rel = format!("prompts/{name}.md");
    fs::read_to_string(root().join(&rel))
        .ok()
        .filter(|t| !t.trim().is_empty())
        .or_else(|| TEMPLATE.iter().find(|(p, _)| *p == rel).map(|(_, body)| body.to_string()))
        .unwrap_or_default()
}

pub fn series_dir() -> PathBuf {
    root().join("series")
}

pub fn prompts_dir() -> PathBuf {
    root().join("prompts")
}

/// Free video skills, no MCP. (repo, folders inside the repo that each hold a SKILL.md)
pub const SKILL_SOURCES: &[(&str, &[&str])] = &[
    ("remotion-dev/skills", &[
        "skills/remotion-best-practices", "skills/remotion-create", "skills/remotion-render",
        "skills/remotion-captions", "skills/remotion-multimedia", "skills/remotion-elements",
        "skills/remotion-markup", "skills/remotion-maps", "skills/remotion-docs", "skills/remotion-studio",
    ]),
    ("heygen-com/hyperframes", &[
        "skills/hyperframes", "skills/hyperframes-cli", "skills/hyperframes-registry", "skills/media-use",
        "skills/slideshow", "skills/style-sampling", "skills/reverse-any-video", "skills/remotion-to-hyperframes",
    ]),
    ("lemomo-ai/lemo-opuscar", &["plugin/skills/lemo-opuscar"]),
    ("feitangyuan/onetake", &["."]),
    ("Vincentwei1021/anything2explainer", &["."]),
    ("browser-use/video-use", &["skills/manim-video"]),
    // Short-form: long video to Shorts (Remotion), and animated story Shorts (three.js).
    ("AgriciDaniel/claude-shorts", &["."]),
    ("mromidev/claude-animated-shorts", &["."]),
    // Editing pack: style cloning, hooks, b-roll, sound design, QA. Some of its skills call paid services.
    ("mrpaidsocial/mrpaidsocial-video-editor-agent", &[".claude/skills/*"]),
    // Audio: earshot makes and listens to sound, foley fetches CC0 sounds from the Openverse API,
    // real-sfx places real recordings on the frame.
    ("Leonxlnx/earshot", &["skills/earshot", "skills/real-sound"]),
    ("ekcheungAI/foley-skill", &["foley"]),
    ("Clipwing/skills", &["skills/real-sfx"]),
    // Planning and research (Chat's plan mode): eleven YouTube channel skills, YouTube search and transcripts
    // through yt-dlp, and shot frames for studying reference videos. All MIT, no keys.
    ("jakeschincariol/youtube-agent-skill", &["skills/*"]),
    ("gupsammy/claudest", &["plugins/claude-research/skills/search-youtube", "plugins/claude-content/skills/extract-frames"]),
];

/// Where earshot's command-line tool lives; agent runs get its bin folder on PATH.
pub fn earshot_dir() -> PathBuf {
    root().join(".tools").join("earshot")
}

/// A Python venv's executables folder: `bin` on macOS and Linux, `Scripts` on Windows.
pub fn venv_bin(venv: &Path) -> PathBuf {
    venv.join(if cfg!(windows) { "Scripts" } else { "bin" })
}

/// Where the Pocket TTS binary lives; agent runs get it on PATH for narration.
pub fn pocket_tts_bin() -> PathBuf {
    root().join(".tools").join("pocket-tts").join("bin")
}

/// Where yt-dlp lives; it downloads TikTok and YouTube videos from their links.
pub fn ytdlp_bin() -> PathBuf {
    root().join(".tools").join("yt-dlp").join("bin")
}

/// yt-dlp's single-file release build for this computer.
pub fn ytdlp_asset(os: &str, arch: &str) -> Option<&'static str> {
    match (os, arch) {
        ("macos", _) => Some("yt-dlp_macos"),
        ("linux", "x86_64") => Some("yt-dlp_linux"),
        ("linux", "aarch64") => Some("yt-dlp_linux_aarch64"),
        ("windows", "x86_64") => Some("yt-dlp.exe"),
        ("windows", "aarch64") => Some("yt-dlp_arm64.exe"),
        _ => None,
    }
}

/// yt-dlp's path, downloading its latest release first if it is not installed. Blocking.
pub fn ensure_ytdlp() -> Result<String, String> {
    if let Some(p) = proc::which_in(&ytdlp_bin(), "yt-dlp") {
        return Ok(p);
    }
    let asset = ytdlp_asset(std::env::consts::OS, std::env::consts::ARCH).ok_or("no yt-dlp build for this computer")?;
    let url = format!("https://github.com/yt-dlp/yt-dlp/releases/latest/download/{asset}");
    let bytes = reqwest::blocking::Client::builder()
        .user_agent("video-studio")
        .build()
        .and_then(|c| c.get(url).send())
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.bytes())
        .map_err(|e| format!("downloading yt-dlp: {e}"))?;
    fs::create_dir_all(ytdlp_bin()).map_err(|e| e.to_string())?;
    let exe = ytdlp_bin().join(if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" });
    fs::write(&exe, &bytes).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    Ok(exe.to_string_lossy().into_owned())
}

/// PATH for agent runs: the studio's own tools (earshot, pocket-tts, yt-dlp) first, then the user's.
pub fn agent_path() -> String {
    let user = std::env::var_os("PATH").unwrap_or_default();
    let ours: Vec<PathBuf> = [venv_bin(&earshot_dir()), pocket_tts_bin(), ytdlp_bin()].into_iter().filter(|d| d.is_dir()).collect();
    let dirs = ours.into_iter().chain(std::env::split_paths(&user));
    std::env::join_paths(dirs).map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| user.to_string_lossy().into_owned())
}

/// The release archive name for this machine, e.g. "pocket-tts-3.3.0-aarch64-apple-darwin.tar.gz".
pub fn pick_pocket_tts_asset<'a>(names: &[&'a str], os: &str, arch: &str) -> Option<&'a str> {
    let triple = match (os, arch) {
        ("macos", "aarch64") => "aarch64-apple-darwin",
        ("macos", "x86_64") => "x86_64-apple-darwin",
        ("linux", "aarch64") => "aarch64-unknown-linux-gnu",
        ("linux", "x86_64") => "x86_64-unknown-linux-gnu",
        ("windows", "x86_64") => "x86_64-pc-windows-msvc",
        _ => return None,
    };
    // The "-v2" builds are for old CPUs without AVX2; the regular one is faster where it runs.
    names.iter().copied().find(|n| n.contains(triple) && !n.contains("-v2") && (n.ends_with(".tar.gz") || n.ends_with(".zip")))
}

/// Downloads Kyutai's standalone Pocket TTS binary (no Python or PyTorch) into .tools/pocket-tts/bin.
/// Best effort: narration falls back to whatever the agent picks if this fails, and the log says why.
pub async fn install_pocket_tts(app: &AppHandle) {
    let dir = pocket_tts_bin();
    let exe = dir.join(if cfg!(windows) { "pocket-tts.exe" } else { "pocket-tts" });
    let staging = root().join(".tools").join("pocket-tts").join("download");
    let fetched = {
        let staging = staging.clone();
        tauri::async_runtime::spawn_blocking(move || -> Result<PathBuf, String> {
            let client = reqwest::blocking::Client::builder().user_agent("video-studio").build().map_err(|e| e.to_string())?;
            let release: serde_json::Value = client
                .get("https://api.github.com/repos/kyutai-labs/pocket-tts/releases/latest")
                .send()
                .and_then(|r| r.error_for_status())
                .and_then(|r| r.json())
                .map_err(|e| format!("release lookup: {e}"))?;
            let assets = release["assets"].as_array().cloned().unwrap_or_default();
            let names: Vec<&str> = assets.iter().filter_map(|a| a["name"].as_str()).collect();
            let name = pick_pocket_tts_asset(&names, std::env::consts::OS, std::env::consts::ARCH).ok_or("no Pocket TTS build for this computer")?;
            let url = assets.iter().find(|a| a["name"] == name).and_then(|a| a["browser_download_url"].as_str()).ok_or("no download link")?;
            let bytes = client.get(url).send().and_then(|r| r.error_for_status()).and_then(|r| r.bytes()).map_err(|e| format!("download: {e}"))?;
            let _ = fs::remove_dir_all(&staging);
            fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
            let archive = staging.join(name);
            fs::write(&archive, &bytes).map_err(|e| e.to_string())?;
            Ok(archive)
        })
        .await
        .map_err(|e| e.to_string())
        .and_then(|r| r)
    };
    let archive = match fetched {
        Ok(a) => a,
        Err(e) => return proc::log(app, format!("pocket-tts: {e}")),
    };
    // tar unpacks .tar.gz everywhere and .zip on Windows 10 and later.
    let Some(tar) = proc::which("tar") else { return proc::log(app, "pocket-tts: tar not found, so it could not be unpacked") };
    if let Err(e) = proc::run(app, &tar, &["-xf".into(), archive.to_string_lossy().into()], &staging, &[]).await {
        return proc::log(app, format!("pocket-tts: unpack failed: {e}"));
    }
    let name = exe.file_name().unwrap().to_owned();
    let found = fn_find(&staging, &name);
    let Some(found) = found else { return proc::log(app, "pocket-tts: the archive had no pocket-tts program") };
    if let Err(e) = fs::create_dir_all(&dir).and_then(|_| fs::copy(&found, &exe).map(|_| ())) {
        return proc::log(app, format!("pocket-tts: could not install: {e}"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&exe, fs::Permissions::from_mode(0o755));
    }
    let _ = fs::remove_dir_all(&staging);
    proc::log(app, "pocket-tts: installed for narration (its voice model downloads on first use)");
}

/// Finds a file by name anywhere under `dir`.
fn fn_find(dir: &Path, name: &std::ffi::OsStr) -> Option<PathBuf> {
    for e in fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(f) = fn_find(&p, name) {
                return Some(f);
            }
        } else if p.file_name() == Some(name) {
            return Some(p);
        }
    }
    None
}

/// A skill entry "parent/*" means every folder in parent that holds a SKILL.md.
fn expand(repo_dir: &Path, sub: &str) -> Vec<String> {
    let Some(parent) = sub.strip_suffix("/*") else { return vec![sub.to_string()] };
    let mut subs: Vec<String> = fs::read_dir(repo_dir.join(parent))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join("SKILL.md").is_file())
        .map(|e| format!("{parent}/{}", e.file_name().to_string_lossy()))
        .collect();
    subs.sort();
    subs
}

pub fn root() -> PathBuf {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).unwrap_or_default();
    PathBuf::from(home).join("VideoStudio")
}

pub fn skills_dir() -> PathBuf {
    root().join(".claude").join("skills")
}

pub fn renders_dir() -> PathBuf {
    root().join("renders")
}

/// Writes any missing template files. Never overwrites, so agent edits survive restarts.
pub fn ensure() -> std::io::Result<()> {
    let root = root();
    for (rel, body) in TEMPLATE {
        let path = root.join(rel);
        if !path.exists() {
            fs::create_dir_all(path.parent().unwrap())?;
            fs::write(path, body)?;
        }
    }
    fs::create_dir_all(renders_dir())?;
    fs::create_dir_all(skills_dir())?;
    // Codex reads .agents/skills; OpenCode and Claude Code read .claude/skills.
    let agents = root.join(".agents");
    if !agents.join("skills").exists() {
        fs::create_dir_all(&agents)?;
        #[cfg(unix)]
        std::os::unix::fs::symlink("../.claude/skills", agents.join("skills"))?;
    }
    Ok(())
}

pub fn installed_skills() -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(skills_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join("SKILL.md").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// One line per installed skill, "- name: description", from each SKILL.md frontmatter.
pub fn skill_index() -> String {
    installed_skills()
        .iter()
        .map(|name| {
            let text = fs::read_to_string(skills_dir().join(name).join("SKILL.md")).unwrap_or_default();
            format!("- {name}: {}\n", describe(&text))
        })
        .collect()
}

/// The frontmatter `description`, cut to one short line.
fn describe(skill_md: &str) -> String {
    let lines: Vec<&str> = skill_md.lines().take_while(|l| !l.starts_with("# ")).collect();
    let Some(at) = lines.iter().position(|l| l.starts_with("description:")) else { return String::new() };
    let first = lines[at]["description:".len()..].trim();
    // YAML block scalars (`>`, `>-`, `|`, `|-`) put the text on the following indented lines.
    let joined;
    let desc = if first.is_empty() || first.starts_with('>') || first.starts_with('|') {
        joined = lines[at + 1..]
            .iter()
            .take_while(|l| l.starts_with(' ') || l.starts_with('\t') || l.trim().is_empty())
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        joined.as_str()
    } else {
        first.trim_matches('"').trim_matches('\'')
    };
    // Bilingual descriptions (Chinese then English): keep the part with the most Latin letters.
    let desc = desc
        .split('。')
        .max_by_key(|part| part.chars().filter(|c| c.is_ascii_alphabetic()).count())
        .unwrap_or(desc)
        .trim();
    let mut out: String = desc.chars().take(220).collect();
    if desc.chars().count() > 220 {
        out.push_str("...");
    }
    out
}

fn skill_name(repo: &str, sub: &str) -> String {
    let base = if sub == "." { repo } else { sub };
    base.rsplit('/').next().unwrap().to_string()
}

/// Clones or updates each skill repo into .cache and copies its skill folders into .claude/skills.
/// Clones a GitHub repo into the skill cache, or updates the copy already there. Returns its folder.
async fn fetch_repo(app: &AppHandle, repo: &str) -> Result<PathBuf, String> {
    let git = proc::which("git").ok_or("git is not installed")?;
    let cache = root().join(".cache").join("skill-repos");
    fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    let dir = cache.join(repo.replace('/', "__"));
    // Some repos keep sample media in Git LFS; skills only need the text and scripts. Bypass the LFS
    // filter entirely too: a broken git-lfs install otherwise aborts the checkout.
    let mut args: Vec<String> = ["-c", "filter.lfs.process=", "-c", "filter.lfs.smudge=", "-c", "filter.lfs.required=false"]
        .map(String::from)
        .to_vec();
    if dir.join(".git").exists() {
        args.extend(["-C".into(), dir.to_string_lossy().into(), "pull".into(), "--ff-only".into(), "-q".into()]);
    } else {
        let url = format!("https://github.com/{repo}");
        args.extend(["clone".into(), "-q".into(), "--depth".into(), "1".into(), url, dir.to_string_lossy().into()]);
    }
    proc::run(app, &git, &args, &cache, &[("GIT_LFS_SKIP_SMUDGE", "1")]).await?;
    Ok(dir)
}

/// Copies one skill folder in, keeping it switched off if the user switched it off.
fn put_skill(from: &Path, name: &str) -> Result<(), String> {
    let to = if disabled_dir().join(name).exists() { disabled_dir().join(name) } else { skills_dir().join(name) };
    let _ = fs::remove_dir_all(&to);
    copy_dir(from, &to).map_err(|e| format!("copy {name}: {e}"))
}

pub async fn install_skills(app: &AppHandle) -> Result<Vec<String>, String> {
    let mut failed = vec![];
    for (repo, subs) in SKILL_SOURCES {
        let dir = match fetch_repo(app, repo).await {
            Ok(d) => d,
            Err(e) => {
                proc::log(app, format!("skipped {repo}: {e}"));
                failed.push(repo.to_string());
                continue;
            }
        };
        for sub in subs.iter().flat_map(|s| expand(&dir, s)) {
            put_skill(&dir.join(&sub), &skill_name(repo, &sub))?;
            proc::log(app, format!("installed skill {}", skill_name(repo, &sub)));
        }
        if *repo == "Leonxlnx/earshot" {
            install_earshot(app, &dir).await;
        }
    }
    install_pocket_tts(app).await;
    // Keep yt-dlp current: video sites change often and old versions stop working.
    let _ = fs::remove_dir_all(ytdlp_bin());
    match tauri::async_runtime::spawn_blocking(ensure_ytdlp).await.map_err(|e| e.to_string()).and_then(|r| r) {
        Ok(_) => proc::log(app, "yt-dlp: installed for downloading videos from links"),
        Err(e) => proc::log(app, format!("yt-dlp: {e}")),
    }
    // The user's own skills: GitHub ones are updated, folder ones copied again from where they live.
    for src in my_sources() {
        let base = if src.kind == "github" {
            match fetch_repo(app, &src.source).await {
                Ok(d) => d,
                Err(e) => {
                    proc::log(app, format!("skipped your skill source {}: {e}", src.source));
                    failed.push(src.source.clone());
                    continue;
                }
            }
        } else {
            PathBuf::from(&src.source)
        };
        for (rel, name) in skill_folders(&base, src.sub.as_deref()) {
            if src.names.contains(&name) {
                put_skill(&base.join(&rel), &name)?;
                proc::log(app, format!("updated your skill {name}"));
            }
        }
    }
    if !failed.is_empty() {
        return Err(format!("could not fetch: {}", failed.join(", ")));
    }
    Ok(installed_skills())
}

// ---------- the user's own skills ----------

pub fn disabled_dir() -> PathBuf {
    root().join(".claude").join("skills-off")
}

/// Where a skill the user added came from, so updates can fetch it again.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct MySource {
    /// "github" or "folder"
    pub kind: String,
    /// "owner/repo" or an absolute folder path
    pub source: String,
    pub sub: Option<String>,
    pub names: Vec<String>,
}

fn my_sources_path() -> PathBuf {
    root().join("my-skills.json")
}

pub fn my_sources() -> Vec<MySource> {
    fs::read_to_string(my_sources_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save_my_sources(v: &[MySource]) -> Result<(), String> {
    fs::write(my_sources_path(), serde_json::to_string_pretty(v).unwrap()).map_err(|e| e.to_string())
}

/// "owner/repo", "https://github.com/owner/repo(.git)" or ".../tree/<branch>/<folder>" -> (owner/repo, folder).
pub fn parse_repo(input: &str) -> Option<(String, Option<String>)> {
    let s = input.trim().trim_end_matches('/');
    let s = s.strip_prefix("https://").or_else(|| s.strip_prefix("http://")).unwrap_or(s);
    let s = s.strip_prefix("www.").unwrap_or(s);
    let s = s.strip_prefix("github.com/").unwrap_or(s);
    let mut parts = s.split('/');
    let owner = parts.next()?;
    let repo = parts.next()?.trim_end_matches(".git");
    let ok = |p: &str| !p.is_empty() && p != "." && p != ".." && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    if !ok(owner) || !ok(repo) {
        return None;
    }
    let rest: Vec<&str> = parts.collect();
    let sub = match rest.as_slice() {
        ["tree" | "blob", _branch, folder @ ..] if !folder.is_empty() => Some(folder.join("/").trim_end_matches("/SKILL.md").to_string()),
        [] => None,
        _ => return None,
    };
    if sub.as_deref().is_some_and(|f| f.split('/').any(|p| p == "..")) {
        return None;
    }
    Some((format!("{owner}/{repo}"), sub))
}

/// Skill folders under `base` (or under `base/sub`): (path relative to base, skill name). Looks four levels deep.
pub fn skill_folders(base: &Path, sub: Option<&str>) -> Vec<(String, String)> {
    fn walk(base: &Path, dir: &Path, depth: u32, out: &mut Vec<(String, String)>) {
        if dir.join("SKILL.md").is_file() {
            let rel = dir.strip_prefix(base).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            out.push((if rel.is_empty() { ".".into() } else { rel }, name));
            return;
        }
        if depth == 0 {
            return;
        }
        let mut kids: Vec<PathBuf> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        kids.sort();
        for k in kids {
            let n = k.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if n == "node_modules" || n == ".git" || (n.starts_with('.') && n != ".claude" && n != ".agents") {
                continue;
            }
            walk(base, &k, depth - 1, out);
        }
    }
    let start = sub.map(|s| base.join(s)).unwrap_or_else(|| base.to_path_buf());
    let mut out = vec![];
    walk(base, &start, 4, &mut out);
    out
}

/// Copies the skills found under `base` in and records where they came from.
fn adopt(base: &Path, kind: &str, source: &str, sub: Option<String>) -> Result<Vec<String>, String> {
    let found = skill_folders(base, sub.as_deref());
    if found.is_empty() {
        return Err("no SKILL.md found there".into());
    }
    let mut sources = my_sources();
    let theirs: Vec<String> = sources.iter().filter(|s| s.source != source).flat_map(|s| s.names.clone()).collect();
    let mut names = vec![];
    for (rel, name) in &found {
        let exists = skills_dir().join(name).exists() || disabled_dir().join(name).exists();
        let mine = sources.iter().any(|s| s.source == source && s.names.contains(name));
        if exists && !mine || theirs.contains(name) {
            return Err(format!("a skill called {name} is already installed"));
        }
        put_skill(&base.join(rel), name)?;
        names.push(name.clone());
    }
    sources.retain(|s| s.source != source);
    sources.push(MySource { kind: kind.into(), source: source.into(), sub, names: names.clone() });
    save_my_sources(&sources)?;
    Ok(names)
}

pub fn add_folder(path: &Path) -> Result<Vec<String>, String> {
    if !path.is_dir() {
        return Err(format!("{} is not a folder", path.display()));
    }
    adopt(path, "folder", &path.to_string_lossy(), None)
}

pub async fn add_github(app: &AppHandle, input: &str) -> Result<Vec<String>, String> {
    let (repo, sub) = parse_repo(input).ok_or("enter a GitHub repo like owner/name or its URL")?;
    let dir = fetch_repo(app, &repo).await?;
    adopt(&dir, "github", &repo, sub)
}

/// Skill names may only name a folder directly inside the skills folders.
fn plain_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
        return Err("bad skill name".into());
    }
    Ok(())
}

/// Switches a skill on or off. Off moves it out of .claude/skills, so no agent sees it.
pub fn set_enabled(name: &str, on: bool) -> Result<(), String> {
    plain_name(name)?;
    let (from, to) = if on { (disabled_dir(), skills_dir()) } else { (skills_dir(), disabled_dir()) };
    if !from.join(name).exists() {
        return Ok(());
    }
    fs::create_dir_all(&to).map_err(|e| e.to_string())?;
    fs::rename(from.join(name), to.join(name)).map_err(|e| e.to_string())
}

/// Removes a skill the user added (only those; built-in skills can be switched off instead).
pub fn remove_mine(name: &str) -> Result<(), String> {
    plain_name(name)?;
    let mut sources = my_sources();
    if !sources.iter().any(|s| s.names.iter().any(|n| n == name)) {
        return Err("only skills you added can be removed; switch built-in ones off instead".into());
    }
    for dir in [skills_dir(), disabled_dir()] {
        let _ = fs::remove_dir_all(dir.join(name));
    }
    for s in &mut sources {
        s.names.retain(|n| n != name);
    }
    sources.retain(|s| !s.names.is_empty());
    save_my_sources(&sources)
}

#[derive(serde::Serialize)]
pub struct SkillInfo {
    pub name: String,
    pub on: bool,
    /// Where a skill the user added came from; None for built-in skills.
    pub mine: Option<String>,
}

pub fn all_skills() -> Vec<SkillInfo> {
    let sources = my_sources();
    let mut v: Vec<SkillInfo> = [(skills_dir(), true), (disabled_dir(), false)]
        .iter()
        .flat_map(|(dir, on)| {
            let on = *on;
            fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.path().join("SKILL.md").is_file()).map(move |e| (e.file_name().to_string_lossy().into_owned(), on))
        })
        .map(|(name, on)| SkillInfo { mine: sources.iter().find(|s| s.names.contains(&name)).map(|s| s.source.clone()), name, on })
        .collect();
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}

/// earshot's skills call the `earshot` command, so install it into a private venv (CPU only, no model download).
/// Best effort: the skills still install if Python is missing, and the log says why.
/// The Python version a venv was made with, read from its pyvenv.cfg ("3.15.2").
fn venv_python_version(venv: &Path) -> Option<String> {
    fs::read_to_string(venv.join("pyvenv.cfg"))
        .ok()?
        .lines()
        .find_map(|l| l.strip_prefix("version").map(|v| v.trim_start_matches([' ', '=', '_', 'i', 'n', 'f', 'o']).trim().to_string()))
}

/// PyTorch, which earshot's listening needs, ships wheels for Python 3.10 to 3.14.
fn torch_supports(version: &str) -> bool {
    let mut parts = version.split('.').filter_map(|p| p.parse::<u32>().ok());
    matches!((parts.next(), parts.next()), (Some(3), Some(minor)) if (10..=14).contains(&minor))
}

async fn install_earshot(app: &AppHandle, repo_dir: &Path) {
    // Prefer a Python that PyTorch supports, so earshot can listen and measure, not only make sounds.
    let Some(python) = ["python3.13", "python3.12", "python3.14", "python3.11", "python3", "python"].iter().find_map(|p| proc::which(p)) else {
        proc::log(app, "earshot: python3 not found, so its command is not installed; install Python 3.10+ and press Install again");
        return;
    };
    let venv = earshot_dir();
    let venv_s = venv.to_string_lossy().into_owned();
    // A venv made on a Python without PyTorch wheels is rebuilt once on a supported one.
    if venv_python_version(&venv).is_some_and(|v| !torch_supports(&v)) && !python.ends_with("python3") && !python.ends_with("python") {
        proc::log(app, "earshot: rebuilding its Python environment on a Python that PyTorch supports");
        let _ = fs::remove_dir_all(&venv);
    }
    if proc::which_in(&venv_bin(&venv), "pip").is_none() {
        if let Err(e) = proc::run(app, &python, &["-m".into(), "venv".into(), venv_s.clone()], &root(), &[]).await {
            proc::log(app, format!("earshot: could not make its Python environment: {e}"));
            return;
        }
    }
    let Some(pip) = proc::which_in(&venv_bin(&venv), "pip") else {
        proc::log(app, "earshot: its Python environment has no pip");
        return;
    };
    // listen (CLAP models), measure (loudness) and images (sheets); the first install downloads PyTorch.
    let spec = format!("{}[listen,measure,images]", repo_dir.to_string_lossy());
    let args = ["install", "-q", "--upgrade", &spec].map(String::from).to_vec();
    proc::log(app, "earshot: installing with its listening and measuring extras (the first time downloads PyTorch, a few hundred MB)");
    match proc::run(app, &pip, &args, &root(), &[]).await {
        Ok(()) => proc::log(app, "earshot: command installed for agents"),
        Err(e) => proc::log(app, format!("earshot: install failed: {e}")),
    }
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        if entry.file_name() == ".git" {
            continue;
        }
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

#[derive(Serialize)]
pub struct MediaFile {
    pub name: String,
    pub path: String,
    pub bytes: u64,
    pub modified: u64,
}

pub fn list_renders() -> Vec<MediaFile> {
    let mut files: Vec<MediaFile> = fs::read_dir(renders_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let meta = e.metadata().ok().filter(|m| m.is_file())?;
            let modified = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
            Some(MediaFile {
                name: e.file_name().to_string_lossy().into_owned(),
                path: e.path().to_string_lossy().into_owned(),
                bytes: meta.len(),
                modified,
            })
        })
        .filter(|f| !f.name.starts_with('.'))
        .collect();
    files.sort_by(|a, b| b.modified.cmp(&a.modified));
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describe_reads_frontmatter() {
        assert_eq!(describe("---\nname: x\ndescription: \"Makes films\"\n---\n# X"), "Makes films");
        assert_eq!(describe("# no frontmatter"), "");
        assert_eq!(describe("---\nname: x\ndescription: >-\n  Cuts long videos\n  into Shorts.\nlicense: MIT\n---"), "Cuts long videos into Shorts.");
        assert_eq!(describe("---\ndescription: |\n  Line one\n\n  line two\n---"), "Line one line two");
        assert_eq!(describe("---\ndescription: 给一个主题。Turn any topic into a video.\n---"), "Turn any topic into a video.");
        assert!(describe(&format!("---\ndescription: {}\n---", "a".repeat(300))).ends_with("..."));
    }

    #[test]
    fn picks_the_ytdlp_build_for_this_computer() {
        assert_eq!(ytdlp_asset("macos", "aarch64"), Some("yt-dlp_macos"));
        assert_eq!(ytdlp_asset("linux", "aarch64"), Some("yt-dlp_linux_aarch64"));
        assert_eq!(ytdlp_asset("windows", "x86_64"), Some("yt-dlp.exe"));
        assert_eq!(ytdlp_asset("freebsd", "x86_64"), None);
    }

    #[test]
    fn knows_which_pythons_pytorch_supports() {
        assert!(torch_supports("3.13.5") && torch_supports("3.10") && torch_supports("3.14.0"));
        assert!(!torch_supports("3.15.2") && !torch_supports("3.9.1") && !torch_supports("garbage"));
        let dir = std::env::temp_dir().join(format!("vs-venv-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("pyvenv.cfg"), "home = /opt/homebrew/bin\nversion_info = 3.15.2\n").unwrap();
        assert_eq!(venv_python_version(&dir).as_deref(), Some("3.15.2"));
        fs::write(dir.join("pyvenv.cfg"), "home = /x\nversion = 3.13.1\n").unwrap();
        assert_eq!(venv_python_version(&dir).as_deref(), Some("3.13.1"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn picks_the_pocket_tts_build_for_this_computer() {
        let names = [
            "pocket-tts-3.3.0-aarch64-apple-darwin.tar.gz",
            "pocket-tts-3.3.0-x86_64-apple-darwin.tar.gz",
            "pocket-tts-3.3.0-x86_64-unknown-linux-gnu-v2.tar.gz",
            "pocket-tts-3.3.0-x86_64-unknown-linux-gnu.tar.gz",
            "pocket-tts-3.3.0-x86_64-pc-windows-msvc.zip",
            "SHA256SUMS",
        ];
        assert_eq!(pick_pocket_tts_asset(&names, "macos", "aarch64"), Some(names[0]));
        assert_eq!(pick_pocket_tts_asset(&names, "linux", "x86_64"), Some(names[3]));
        assert_eq!(pick_pocket_tts_asset(&names, "windows", "x86_64"), Some(names[4]));
        assert_eq!(pick_pocket_tts_asset(&names, "freebsd", "x86_64"), None);
    }

    #[test]
    fn parses_github_repo_links() {
        assert_eq!(parse_repo("AgriciDaniel/claude-shorts"), Some(("AgriciDaniel/claude-shorts".into(), None)));
        assert_eq!(parse_repo("https://github.com/heygen-com/hyperframes.git/"), Some(("heygen-com/hyperframes".into(), None)));
        assert_eq!(parse_repo("github.com/Clipwing/skills/tree/main/skills/real-sfx"), Some(("Clipwing/skills".into(), Some("skills/real-sfx".into()))));
        assert_eq!(parse_repo("https://github.com/a/b/blob/main/x/SKILL.md"), Some(("a/b".into(), Some("x".into()))));
        assert_eq!(parse_repo("not a repo"), None);
        assert_eq!(parse_repo("a/b/tree/main/../../etc"), None);
        assert_eq!(parse_repo("../x"), None);
    }

    #[test]
    fn finds_every_skill_folder() {
        let dir = std::env::temp_dir().join(format!("vs-find-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for p in ["skills/a", "skills/b/inner", "node_modules/x", ".claude/skills/c"] {
            fs::create_dir_all(dir.join(p)).unwrap();
        }
        for p in ["skills/a", "skills/b/inner", "node_modules/x", ".claude/skills/c"] {
            fs::write(dir.join(p).join("SKILL.md"), "x").unwrap();
        }
        let names: Vec<String> = skill_folders(&dir, None).into_iter().map(|(_, n)| n).collect();
        assert_eq!(names, ["c", "a", "inner"]);
        assert_eq!(skill_folders(&dir, Some("skills/a")), [("skills/a".to_string(), "a".to_string())]);
        fs::write(dir.join("SKILL.md"), "root").unwrap();
        assert_eq!(skill_folders(&dir, None)[0].0, ".");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn expands_a_folder_of_skills() {
        let dir = std::env::temp_dir().join(format!("vs-expand-{}", std::process::id()));
        for name in ["b-skill", "a-skill", "not-a-skill"] {
            fs::create_dir_all(dir.join(".claude/skills").join(name)).unwrap();
        }
        fs::write(dir.join(".claude/skills/a-skill/SKILL.md"), "x").unwrap();
        fs::write(dir.join(".claude/skills/b-skill/SKILL.md"), "x").unwrap();
        assert_eq!(expand(&dir, ".claude/skills/*"), [".claude/skills/a-skill", ".claude/skills/b-skill"]);
        assert_eq!(expand(&dir, "foley"), ["foley"]);
        assert_eq!(skill_name("mrpaidsocial/x", ".claude/skills/a-skill"), "a-skill");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn skill_names_come_from_last_path_part() {
        assert_eq!(skill_name("feitangyuan/onetake", "."), "onetake");
        assert_eq!(skill_name("lemomo-ai/lemo-opuscar", "plugin/skills/lemo-opuscar"), "lemo-opuscar");
        assert_eq!(skill_name("browser-use/video-use", "skills/manim-video"), "manim-video");
    }
}
