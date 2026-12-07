//! Series: episode-by-episode videos that stay consistent. Each series lives in
//! ~/VideoStudio/series/<slug>/ with `bible.md` (the fixed truth), `episodes/NN.md` (one note per
//! episode, written by the agent in the protocol's format) and `assets/` (reusable pieces).
//! Every episode prompt carries the same Series Context Protocol: bible, episode log, then the rules.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Earlier episodes beyond this many are summarised by their logline, so the context stays bounded.
const FULL_NOTES: usize = 8;

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct NewSeries {
    pub title: String,
    pub premise: String,
    pub audience: String,
    pub tone: String,
    pub characters: String,
    pub look: String,
    pub pattern: String,
    pub rules: String,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct SeriesInfo {
    pub slug: String,
    pub title: String,
    pub episodes: u32,
    pub dir: String,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct EpisodeNote {
    pub number: u32,
    pub title: String,
    pub logline: String,
    pub path: String,
}

pub fn slugify(title: &str) -> String {
    let s: String = title.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let s = s.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
    s.chars().take(48).collect::<String>().trim_end_matches('-').to_string()
}

/// Only slugs this module produces can name a folder, so a request can never point outside the series root.
fn folder(root: &Path, slug: &str) -> Result<PathBuf, String> {
    if slug.is_empty() || !slug.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
        return Err("bad series name".into());
    }
    let dir = root.join(slug);
    if dir.join("bible.md").is_file() { Ok(dir) } else { Err(format!("no series called {slug}")) }
}

fn bible(n: &NewSeries) -> String {
    let or = |s: &str, d: &str| if s.trim().is_empty() { d.to_string() } else { s.trim().to_string() };
    format!(
        "# {title}\n\n\
         ## Premise\n{premise}\n\n\
         ## Audience\n{audience}\n\n\
         ## Tone and voice\n{tone}\n\n\
         ## Characters\n{characters}\n\n\
         ## Look\n{look}\n\n\
         ## Episode pattern\n{pattern}\n\n\
         ## Series rules\n{rules}\n",
        title = n.title.trim(),
        premise = or(&n.premise, "(not set)"),
        audience = or(&n.audience, "(not set)"),
        tone = or(&n.tone, "(not set)"),
        characters = or(&n.characters, "(none fixed yet; the first episode defines them)"),
        look = or(&n.look, "(the first episode defines it; later episodes match it)"),
        pattern = or(&n.pattern, "1. Cold open\n2. Recurring title sting\n3. The episode's story\n4. Payoff\n5. Tease for the next episode"),
        rules = or(&n.rules, "(none)"),
    )
}

pub fn create(root: &Path, n: &NewSeries) -> Result<SeriesInfo, String> {
    let slug = slugify(&n.title);
    if slug.is_empty() {
        return Err("give the series a title".into());
    }
    let dir = root.join(&slug);
    if dir.exists() {
        return Err(format!("a series called {slug} already exists"));
    }
    fs::create_dir_all(dir.join("episodes")).map_err(|e| e.to_string())?;
    fs::create_dir_all(dir.join("assets")).map_err(|e| e.to_string())?;
    fs::write(dir.join("bible.md"), bible(n)).map_err(|e| e.to_string())?;
    info(root, &slug)
}

fn notes(dir: &Path) -> Vec<(u32, PathBuf)> {
    let mut v: Vec<(u32, PathBuf)> = fs::read_dir(dir.join("episodes"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some((e.path().file_stem()?.to_str()?.parse::<u32>().ok()?, e.path())))
        .filter(|(_, p)| p.extension().is_some_and(|x| x == "md"))
        .collect();
    v.sort();
    v
}

fn info(root: &Path, slug: &str) -> Result<SeriesInfo, String> {
    let dir = folder(root, slug)?;
    let bible = fs::read_to_string(dir.join("bible.md")).unwrap_or_default();
    let title = bible.lines().find_map(|l| l.strip_prefix("# ")).unwrap_or(slug).trim().to_string();
    Ok(SeriesInfo { slug: slug.into(), title, episodes: notes(&dir).len() as u32, dir: dir.to_string_lossy().into() })
}

pub fn list(root: &Path) -> Vec<SeriesInfo> {
    let mut v: Vec<SeriesInfo> = fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| info(root, e.file_name().to_str()?).ok())
        .collect();
    v.sort_by(|a, b| a.title.cmp(&b.title));
    v
}

fn parse_note(number: u32, path: &Path) -> EpisodeNote {
    let text = fs::read_to_string(path).unwrap_or_default();
    let title = text.lines().find_map(|l| l.strip_prefix("# ")).map(|t| t.split_once(':').map(|(_, r)| r).unwrap_or(t).trim().to_string()).unwrap_or_default();
    let logline = text.lines().find_map(|l| l.strip_prefix("Logline:")).unwrap_or("").trim().to_string();
    EpisodeNote { number, title, logline, path: path.to_string_lossy().into() }
}

pub fn episodes(root: &Path, slug: &str) -> Result<Vec<EpisodeNote>, String> {
    let dir = folder(root, slug)?;
    Ok(notes(&dir).iter().map(|(n, p)| parse_note(*n, p)).collect())
}

pub fn next_episode(root: &Path, slug: &str) -> Result<u32, String> {
    let dir = folder(root, slug)?;
    Ok(notes(&dir).last().map(|(n, _)| n + 1).unwrap_or(1))
}

pub fn note_path(root: &Path, slug: &str, number: u32) -> Result<PathBuf, String> {
    Ok(folder(root, slug)?.join("episodes").join(format!("{number:02}.md")))
}

/// The Series Context Protocol block for episode `number`: bible, episode log, protocol rules, the task.
/// Paths are relative to the studio root, where the agent runs.
pub fn context(root: &Path, slug: &str, number: u32, protocol: &str) -> Result<String, String> {
    let dir = folder(root, slug)?;
    let bible = fs::read_to_string(dir.join("bible.md")).map_err(|e| e.to_string())?;
    let all = notes(&dir);
    let cut = all.len().saturating_sub(FULL_NOTES);
    let mut log = String::new();
    for (i, (n, path)) in all.iter().enumerate() {
        if i < cut {
            let note = parse_note(*n, path);
            log += &format!("- Episode {n}: {}. {}\n", note.title, note.logline);
        } else {
            log += &format!("\n{}\n", fs::read_to_string(path).unwrap_or_default().trim());
        }
    }
    if log.is_empty() {
        log = "(This is the first episode. It sets the characters, look and recurring segments that every later episode follows.)".into();
    }
    Ok(format!(
        "=== SERIES BIBLE: series/{slug}/bible.md ===\n{bible}\n\n\
         === EPISODE LOG ({count} earlier episodes) ===\n{log}\n\n\
         === {protocol}\n\n\
         === THIS TASK ===\n\
         You are making Episode {number}. Series assets folder: series/{slug}/assets/. \
         Write this episode's note to series/{slug}/episodes/{number:02}.md, with \"# Episode {number}:\" as its first line.",
        bible = bible.trim(),
        count = all.len(),
        protocol = protocol.trim().trim_start_matches('#').trim(),
    ))
}

/// If the agent skipped the note, write a minimal one so the next episode still has continuity.
pub fn ensure_note(root: &Path, slug: &str, number: u32, title: &str, idea: &str) -> Result<bool, String> {
    let path = note_path(root, slug, number)?;
    if path.is_file() {
        return Ok(false);
    }
    let note = format!(
        "# Episode {number}: {title}\nLogline: {idea}\n\n## Summary\n{idea}\n\n## Characters\n(not recorded)\n\n## New canon\n(not recorded)\n\n\
         ## Open threads\n(not recorded)\n\n## Next episode hook\n(not recorded)\n\n## Look and assets\n(not recorded)\n\n## Skills used\n(not recorded)\n"
    );
    fs::write(path, note).map_err(|e| e.to_string())?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vs-series-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn creates_lists_and_numbers_episodes() {
        let root = temp("a");
        let s = create(&root, &NewSeries { title: "Space: The Quiet Parts!".into(), premise: "Odd facts".into(), ..Default::default() }).unwrap();
        assert_eq!(s.slug, "space-the-quiet-parts");
        assert!(create(&root, &NewSeries { title: "Space the quiet parts".into(), ..Default::default() }).is_err());
        assert_eq!(next_episode(&root, &s.slug).unwrap(), 1);
        assert!(ensure_note(&root, &s.slug, 1, "Black holes", "Why black holes are quiet").unwrap());
        assert!(!ensure_note(&root, &s.slug, 1, "x", "y").unwrap());
        assert_eq!(next_episode(&root, &s.slug).unwrap(), 2);
        let eps = episodes(&root, &s.slug).unwrap();
        assert_eq!((eps[0].number, eps[0].title.as_str(), eps[0].logline.as_str()), (1, "Black holes", "Why black holes are quiet"));
        assert_eq!(list(&root)[0].title, "Space: The Quiet Parts!");
        assert!(folder(&root, "../etc").is_err() && folder(&root, "missing").is_err());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn context_carries_bible_log_protocol_and_task_and_stays_bounded() {
        let root = temp("b");
        let s = create(&root, &NewSeries { title: "Tiny Robots".into(), pattern: "1. Cold open\n2. Lab sting".into(), ..Default::default() }).unwrap();
        let first = context(&root, &s.slug, 1, "# Series Context Protocol\nRules").unwrap();
        assert!(first.contains("# Tiny Robots") && first.contains("2. Lab sting") && first.contains("This is the first episode"));
        assert!(first.contains("SERIES CONTEXT PROTOCOL") || first.contains("Series Context Protocol"));
        assert!(first.contains("series/tiny-robots/episodes/01.md") && first.contains("# Episode 1:"));
        for n in 1..=10 {
            ensure_note(&root, &s.slug, n, &format!("Title {n}"), &format!("Idea {n}")).unwrap();
        }
        let ctx = context(&root, &s.slug, 11, "Rules").unwrap();
        assert!(ctx.contains("- Episode 1: Title 1. Idea 1") && ctx.contains("- Episode 2: Title 2. Idea 2"));
        assert!(ctx.contains("# Episode 10: Title 10\nLogline: Idea 10") && !ctx.contains("# Episode 2: Title 2"));
        assert!(ctx.contains("10 earlier episodes") && ctx.contains("episodes/11.md"));
        fs::remove_dir_all(&root).unwrap();
    }
}
