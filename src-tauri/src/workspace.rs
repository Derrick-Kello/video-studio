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
];

/// Where earshot's command-line tool lives; agent runs get its bin folder on PATH.
pub fn earshot_dir() -> PathBuf {
    root().join(".tools").join("earshot")
}

/// A Python venv's executables folder: `bin` on macOS and Linux, `Scripts` on Windows.
pub fn venv_bin(venv: &Path) -> PathBuf {
    venv.join(if cfg!(windows) { "Scripts" } else { "bin" })
}

/// PATH for agent runs: the studio's own tools first, then the user's.
pub fn agent_path() -> String {
    let user = std::env::var_os("PATH").unwrap_or_default();
    let bin = venv_bin(&earshot_dir());
    if !bin.is_dir() {
        return user.to_string_lossy().into_owned();
    }
    let dirs = std::iter::once(bin).chain(std::env::split_paths(&user));
    std::env::join_paths(dirs).map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| user.to_string_lossy().into_owned())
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
pub async fn install_skills(app: &AppHandle) -> Result<Vec<String>, String> {
    let git = proc::which("git").ok_or("git is not installed")?;
    let cache = root().join(".cache").join("skill-repos");
    fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    // Some repos keep sample media in Git LFS; skills only need the text and scripts.
    let lfs_off = [("GIT_LFS_SKIP_SMUDGE", "1")];
    let mut failed = vec![];
    for (repo, subs) in SKILL_SOURCES {
        let dir = cache.join(repo.replace('/', "__"));
        // Also bypass the LFS filter entirely: a broken git-lfs install otherwise aborts the checkout.
        let mut args: Vec<String> = ["-c", "filter.lfs.process=", "-c", "filter.lfs.smudge=", "-c", "filter.lfs.required=false"]
            .map(String::from)
            .to_vec();
        if dir.join(".git").exists() {
            args.extend(["-C".into(), dir.to_string_lossy().into(), "pull".into(), "--ff-only".into(), "-q".into()]);
        } else {
            let url = format!("https://github.com/{repo}");
            args.extend(["clone".into(), "-q".into(), "--depth".into(), "1".into(), url, dir.to_string_lossy().into()]);
        }
        if let Err(e) = proc::run(app, &git, &args, &cache, &lfs_off).await {
            proc::log(app, format!("skipped {repo}: {e}"));
            failed.push(*repo);
            continue;
        }
        for sub in subs.iter().flat_map(|s| expand(&dir, s)) {
            let to = skills_dir().join(skill_name(repo, &sub));
            let _ = fs::remove_dir_all(&to);
            copy_dir(&dir.join(&sub), &to).map_err(|e| format!("copy {repo}/{sub}: {e}"))?;
            proc::log(app, format!("installed skill {}", skill_name(repo, &sub)));
        }
        if *repo == "Leonxlnx/earshot" {
            install_earshot(app, &dir).await;
        }
    }
    if !failed.is_empty() {
        return Err(format!("could not fetch: {}", failed.join(", ")));
    }
    Ok(installed_skills())
}

/// earshot's skills call the `earshot` command, so install it into a private venv (CPU only, no model download).
/// Best effort: the skills still install if Python is missing, and the log says why.
async fn install_earshot(app: &AppHandle, repo_dir: &Path) {
    let Some(python) = proc::which("python3").or_else(|| proc::which("python")) else {
        proc::log(app, "earshot: python3 not found, so its command is not installed; install Python 3.10+ and press Install again");
        return;
    };
    let venv = earshot_dir();
    let venv_s = venv.to_string_lossy().into_owned();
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
    let args = ["install", "-q", "--upgrade", &repo_dir.to_string_lossy()].map(String::from).to_vec();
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
