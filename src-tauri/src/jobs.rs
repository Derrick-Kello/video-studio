//! Every generation is a job saved in ~/VideoStudio/jobs/<id>/: the full brief, the settings needed to
//! finish it, and a transcript of what each agent did. When an agent stops (a usage limit, a crash, the
//! app closing), another agent, model or Claude account continues the same job from where it stopped.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Who makes the thumbnail for a 16:9 master.
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Thumbnail {
    /// The agent that made the video, following prompts/thumbnail.md.
    #[default]
    Same,
    /// A frame from the video, no AI.
    Frame,
    /// Another agent, after the video exists.
    Agent { id: String, model: Option<String>, account: Option<String> },
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Attempt {
    /// e.g. "claude (opus)" or "ollama llama3"
    pub agent: String,
    pub at: u64,
    /// "done", "limit" or "stopped: <reason>"
    pub outcome: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Job {
    pub id: String,
    pub created: u64,
    pub idea: String,
    pub out_rel: String,
    pub vertical: bool,
    pub cut_for: Vec<String>,
    pub cut_max: u32,
    pub series: Option<(String, u32)>,
    pub wants_thumbnail: bool,
    pub thumbnail: Thumbnail,
    pub resources_brief: String,
    /// The full brief a coding agent gets.
    pub brief: String,
    /// The full request a local Ollama model gets.
    pub ollama_user: String,
    /// "running", "limit", "stopped", "done" or "discarded"
    pub status: String,
    pub message: String,
    pub attempts: Vec<Attempt>,
}

pub fn dir(root: &Path) -> PathBuf {
    root.join("jobs")
}

/// Job ids are the render's file stem; only those characters may name a folder.
fn folder(root: &Path, id: &str) -> Result<PathBuf, String> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("bad job id".into());
    }
    Ok(dir(root).join(id))
}

pub fn save(root: &Path, job: &Job) -> Result<(), String> {
    let f = folder(root, &job.id)?;
    fs::create_dir_all(&f).map_err(|e| e.to_string())?;
    let tmp = f.join("job.json.tmp");
    fs::write(&tmp, serde_json::to_string_pretty(job).unwrap()).map_err(|e| e.to_string())?;
    fs::rename(tmp, f.join("job.json")).map_err(|e| e.to_string())
}

pub fn load(root: &Path, id: &str) -> Result<Job, String> {
    let text = fs::read_to_string(folder(root, id)?.join("job.json")).map_err(|_| format!("no job called {id}"))?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

pub fn activity_path(root: &Path, id: &str) -> Result<PathBuf, String> {
    Ok(folder(root, id)?.join("activity.log"))
}

/// Jobs that did not finish, newest first.
pub fn unfinished(root: &Path) -> Vec<Job> {
    let mut v: Vec<Job> = fs::read_dir(dir(root))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| load(root, e.file_name().to_str()?).ok())
        .filter(|j| matches!(j.status.as_str(), "running" | "limit" | "stopped"))
        .collect();
    v.sort_by(|a, b| b.created.cmp(&a.created));
    v
}

/// Files the agents created or changed since `since` (seconds), relative to the studio root.
/// Only the places agents work in; tool caches and installed skills are skipped.
pub fn changed_files(root: &Path, since: u64, limit: usize) -> Vec<String> {
    fn walk(base: &Path, dir: &Path, since: u64, out: &mut Vec<(u64, String)>) {
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name == "node_modules" {
                continue;
            }
            let path = e.path();
            if path.is_dir() {
                walk(base, &path, since, out);
            } else if let Some(t) = e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()) {
                if t.as_secs() >= since {
                    out.push((t.as_secs(), path.strip_prefix(base).unwrap_or(&path).to_string_lossy().into_owned()));
                }
            }
        }
    }
    let mut out = vec![];
    for top in ["src", "public", "renders", "series", "scenes", "compositions", "assets"] {
        walk(root, &root.join(top), since, &mut out);
    }
    for e in fs::read_dir(root).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_file() && !e.file_name().to_string_lossy().starts_with('.') {
            if let Some(t) = e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()) {
                if t.as_secs() >= since {
                    out.push((t.as_secs(), e.file_name().to_string_lossy().into_owned()));
                }
            }
        }
    }
    out.sort();
    out.into_iter().rev().take(limit).map(|(_, p)| p).collect()
}

/// The last `n` lines of a text.
pub fn tail(text: &str, n: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

/// The handoff added to the original brief when another agent continues a job.
pub fn continuation(job: &Job, activity_tail: &str, changed: &[String]) -> String {
    let before: Vec<String> = job.attempts.iter().map(|a| format!("- {} ({})", a.agent, a.outcome)).collect();
    let files = if changed.is_empty() { "(none yet)".to_string() } else { changed.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n") };
    let activity = if activity_tail.trim().is_empty() { "(no record)".to_string() } else { activity_tail.to_string() };
    format!(
        "\n\n=== CONTINUING AN UNFINISHED JOB ===\n\
         This job was started by another agent that stopped before it finished:\n{before}\n\n\
         Do not start over. The work it already did is in this workspace.\n\
         Files created or changed since the job began, newest first:\n{files}\n\n\
         The last things the earlier agent did:\n{activity}\n\n\
         1. Read those files and check what is finished and what is missing or broken.\n\
         2. Keep the earlier decisions (skills, script, style, assets) unless they are broken.\n\
         3. Finish the remaining steps and make sure every output the brief asks for exists, above all {out}.\n\
         4. Say what you found finished, what you fixed, and what you added.",
        before = before.join("\n"),
        out = job.out_rel,
    )
}

/// Rebuilds a job from a Claude Code session transcript (`~/.claude/projects/<studio>/<session>.jsonl`)
/// whose first message is a Video Studio brief. Returns the job and its readable activity lines.
/// This brings back runs that stopped before jobs were saved, or whose job record is missing.
pub fn from_transcript(transcript: &str, mtime: u64) -> Option<(Job, Vec<String>)> {
    let mut lines = transcript.lines().filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok());
    let first = lines.find(|j| j["type"] == "user")?;
    let content = &first["message"]["content"];
    let brief = match content.as_str() {
        Some(s) => s.to_string(),
        None => content.as_array()?.iter().filter_map(|c| c["text"].as_str()).collect::<Vec<_>>().join("\n"),
    };
    let after = |marker: &str| brief.find(marker).map(|i| &brief[i + marker.len()..]);
    let out_rel = after("the final MP4 must exist at ")?.split(|c: char| c.is_whitespace() || c == '(').next()?.to_string();
    if !out_rel.starts_with("renders/") || !out_rel.ends_with(".mp4") {
        return None;
    }
    let id = out_rel.trim_start_matches("renders/").trim_end_matches(".mp4").to_string();
    let idea: String = after("Make this video: ")?.lines().find(|l| !l.trim().is_empty())?.trim().chars().take(160).collect();
    let vertical = brief.contains("--width=1080 --height=1920");
    let resources_brief = after("Resources the user attached")
        .map(|r| format!("Resources the user attached{}", r.split("\n\n").next().unwrap_or("")))
        .unwrap_or_default();
    let series = after("=== SERIES BIBLE: series/").and_then(|r| {
        let slug = r.split('/').next()?.to_string();
        let n = after("You are making Episode ")?.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()?;
        Some((slug, n))
    });

    let rest: Vec<serde_json::Value> = transcript.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let activity: Vec<String> = rest.iter().flat_map(|j| crate::agent_log::describe(&j.to_string())).collect();
    let limited = activity.iter().any(|l| crate::agent_log::is_limit(l));
    let last_words = activity.iter().rev().find(|l| l.starts_with("agent: ")).map(|l| l.trim_start_matches("agent: ").to_string()).unwrap_or_default();
    let created = id.rsplit('-').next().and_then(|t| t.parse().ok()).unwrap_or(mtime);
    let job = Job {
        id,
        created,
        idea,
        out_rel,
        vertical,
        // shortcut: the platform list is not in the brief; one shared vertical cut serves all three anyway.
        cut_for: if brief.contains("short_clip") { ["shorts", "tiktok", "reels"].map(String::from).to_vec() } else { vec![] },
        cut_max: 180,
        series,
        wants_thumbnail: !vertical,
        thumbnail: Thumbnail::Same,
        resources_brief,
        ollama_user: String::new(),
        status: if limited { "limit" } else { "stopped" }.into(),
        message: last_words,
        attempts: vec![Attempt { agent: "claude".into(), at: mtime, outcome: if limited { "limit".into() } else { "stopped".into() } }],
        brief,
    };
    Some((job, activity))
}

/// Recovers stopped runs from Claude Code transcripts: only those with no job record and no finished video.
pub fn recover(root: &Path, transcripts: &[PathBuf]) -> Vec<String> {
    let mut recovered = vec![];
    for path in transcripts {
        let Ok(text) = fs::read_to_string(path) else { continue };
        let mtime = fs::metadata(path).ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
        let Some((job, activity)) = from_transcript(&text, mtime) else { continue };
        if root.join(&job.out_rel).exists() || folder(root, &job.id).map(|f| f.join("job.json").exists()).unwrap_or(true) {
            continue;
        }
        if save(root, &job).is_ok() {
            if let Ok(p) = activity_path(root, &job.id) {
                let _ = fs::write(p, activity.join("\n") + "\n");
            }
            recovered.push(job.id);
        }
    }
    recovered
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(id: &str, status: &str, created: u64) -> Job {
        Job {
            id: id.into(),
            created,
            idea: "black holes".into(),
            out_rel: format!("renders/{id}.mp4"),
            vertical: false,
            cut_for: vec![],
            cut_max: 180,
            series: None,
            wants_thumbnail: true,
            thumbnail: Thumbnail::Same,
            resources_brief: String::new(),
            brief: "BRIEF".into(),
            ollama_user: String::new(),
            status: status.into(),
            message: String::new(),
            attempts: vec![Attempt { agent: "claude (opus)".into(), at: 1, outcome: "limit".into() }],
        }
    }

    #[test]
    fn saves_loads_and_lists_unfinished_newest_first() {
        let root = std::env::temp_dir().join(format!("vs-jobs-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for (id, status, t) in [("video-1", "limit", 1), ("video-2", "done", 2), ("video-3", "stopped", 3), ("video-4", "discarded", 4)] {
            save(&root, &job(id, status, t)).unwrap();
        }
        assert_eq!(load(&root, "video-1").unwrap().attempts[0].outcome, "limit");
        let ids: Vec<String> = unfinished(&root).into_iter().map(|j| j.id).collect();
        assert_eq!(ids, ["video-3", "video-1"]);
        assert!(load(&root, "../x").is_err() && activity_path(&root, "a/b").is_err());

        fs::create_dir_all(root.join("src")).unwrap();
        fs::create_dir_all(root.join("node_modules/x")).unwrap();
        fs::write(root.join("src/Scene.tsx"), "x").unwrap();
        fs::write(root.join("node_modules/x/a.js"), "x").unwrap();
        let changed = changed_files(&root, 0, 10);
        assert!(changed.contains(&"src/Scene.tsx".to_string()) && !changed.iter().any(|c| c.contains("node_modules")));
        assert!(changed_files(&root, u64::MAX, 10).is_empty());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn rebuilds_a_stopped_run_from_a_claude_transcript() {
        let brief = "You are in a video workspace.\n\nMake this video: VIDEO AI STUDIO launch film\n\nROLE\n\n\
                     Resources the user attached, already copied into this workspace:\n- public/resources/video-1796681008/a.png (image, USE IN THE VIDEO).\n\n\
                     When you finish, the final MP4 must exist at renders/video-1796681008.mp4 (create folders as needed). short_clip";
        let transcript = [
            serde_json::json!({"type":"user","message":{"role":"user","content": brief}}).to_string(),
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Write","input":{"file_path":"src/launch/timing.ts"}}]}}"#.to_string(),
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"You've hit your 5-hour limit · resets 1:20am"}]}}"#.to_string(),
        ].join("\n");
        let (job, activity) = from_transcript(&transcript, 5).unwrap();
        assert_eq!((job.id.as_str(), job.out_rel.as_str(), job.created), ("video-1796681008", "renders/video-1796681008.mp4", 1796681008));
        assert_eq!(job.idea, "VIDEO AI STUDIO launch film");
        assert_eq!(job.status, "limit");
        assert!(job.resources_brief.contains("a.png") && job.brief.starts_with("You are in a video workspace"));
        assert!(!job.vertical && job.wants_thumbnail && job.cut_for.len() == 3);
        assert!(activity.contains(&"write: src/launch/timing.ts".to_string()));
        assert!(from_transcript("{\"type\":\"user\",\"message\":{\"content\":\"hello\"}}", 1).is_none());

        let root = std::env::temp_dir().join(format!("vs-recover-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let t = root.join("s.jsonl");
        fs::write(&t, &transcript).unwrap();
        assert_eq!(recover(&root, &[t.clone()]), ["video-1796681008"]);
        assert!(recover(&root, &[t]).is_empty(), "never recovered twice");
        assert!(fs::read_to_string(activity_path(&root, "video-1796681008").unwrap()).unwrap().contains("5-hour limit"));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn continuation_hands_over_files_activity_and_target() {
        let text = continuation(&job("video-9", "limit", 1), "$ npx remotion render", &["src/Generated.tsx".into()]);
        assert!(text.contains("- claude (opus) (limit)") && text.contains("- src/Generated.tsx"));
        assert!(text.contains("$ npx remotion render") && text.contains("renders/video-9.mp4") && text.contains("Do not start over"));
        assert_eq!(tail("a\nb\nc", 2), "b\nc");
    }
}
