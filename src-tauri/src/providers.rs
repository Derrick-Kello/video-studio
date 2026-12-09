//! Model providers, all already set up on this machine. No API keys:
//! - coding agents signed in with their own accounts, working inside the studio with skills
//! - models served by a local Ollama

use serde::Serialize;
use serde_json::json;
use std::path::{Path, PathBuf};

/// (id, display name, binary)
pub const AGENT_CLIS: &[(&str, &str, &str)] = &[
    ("claude", "Claude Code", "claude"),
    ("opencode", "OpenCode", "opencode"),
    ("codex", "Codex CLI", "codex"),
    ("gemini", "Gemini CLI", "gemini"),
    ("cursor", "Cursor CLI", "cursor-agent"),
    ("qwen", "Qwen Code", "qwen"),
    ("antigravity", "Antigravity CLI", "agy"),
];

#[derive(Serialize)]
pub struct DetectedCli {
    pub id: &'static str,
    pub name: &'static str,
    pub path: Option<String>,
}

pub fn detect_clis() -> Vec<DetectedCli> {
    AGENT_CLIS
        .iter()
        .map(|(id, name, bin)| DetectedCli { id, name, path: crate::proc::which(bin) })
        .collect()
}

#[derive(Serialize)]
pub struct ClaudeAccount {
    pub name: String,
    pub email: Option<String>,
    /// Claude Code config folder for CLAUDE_CONFIG_DIR; None means the default ~/.claude login.
    pub dir: Option<String>,
}

fn email_from(claude_json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(claude_json).ok()?;
    v["oauthAccount"]["emailAddress"].as_str().map(String::from)
}

fn email_in(path: &Path) -> Option<String> {
    email_from(&std::fs::read_to_string(path).ok()?)
}

/// The default Claude Code login plus every account folder Codeship keeps (one CLAUDE_CONFIG_DIR each).
pub fn claude_accounts() -> Vec<ClaudeAccount> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let mut accounts = vec![ClaudeAccount { name: "Default".into(), email: email_in(&home.join(".claude.json")), dir: None }];
    let codeship = home.join("Library/Application Support/Codeship/claude-accounts");
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(codeship)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join(".claude.json").is_file())
        .collect();
    dirs.sort();
    for dir in dirs {
        accounts.push(ClaudeAccount {
            name: dir.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            email: email_in(&dir.join(".claude.json")),
            dir: Some(dir.to_string_lossy().into_owned()),
        });
    }
    accounts
}

/// Models an agent can be pointed at with --model. Empty means "type one in".
pub fn agent_models(id: &str) -> Vec<String> {
    match id {
        "claude" => ["fable", "opus", "sonnet", "haiku"].map(String::from).to_vec(),
        "opencode" => crate::proc::which("opencode")
            .and_then(|bin| std::process::Command::new(bin).arg("models").output().ok())
            .map(|out| String::from_utf8_lossy(&out.stdout).lines().map(str::trim).filter(|l| l.contains('/')).map(String::from).collect())
            .unwrap_or_default(),
        _ => vec![],
    }
}

/// Headless, auto-approving invocation for each agent CLI. The process runs with cwd = studio root.
pub fn agent_args(id: &str, prompt: &str, model: Option<&str>) -> Option<Vec<String>> {
    let mut args: Vec<String> = match id {
        // Streaming JSON so the activity log can show each skill, command and file as it happens.
        "claude" => ["-p", prompt, "--dangerously-skip-permissions", "--output-format", "stream-json", "--verbose"].map(String::from).to_vec(),
        "opencode" => ["run", "--auto", "--format", "json", prompt].map(String::from).to_vec(),
        "codex" => ["exec", "--json", "-s", "workspace-write", "--skip-git-repo-check", prompt].map(String::from).to_vec(),
        "gemini" | "qwen" => vec!["-p".into(), prompt.into(), "--yolo".into()],
        "cursor" => vec!["-p".into(), prompt.into(), "--force".into()],
        "antigravity" => ["-p", prompt, "--dangerously-skip-permissions", "--output-format", "stream-json"].map(String::from).to_vec(),
        _ => return None,
    };
    if let Some(m) = model.filter(|m| !m.trim().is_empty()) {
        args.extend(["--model".into(), m.trim().into()]);
    }
    Some(args)
}

/// Everything the main agent needs for one generation.
pub struct Brief<'a> {
    pub idea: &'a str,
    /// The Series Context Protocol block when this is an episode of a series.
    pub series_context: Option<&'a str>,
    /// What the attached files are and how they may be used; empty when none.
    pub resources: &'a str,
    /// The long-form or short-form template text.
    pub template: &'a str,
    pub vertical: bool,
    pub out_rel: &'a str,
    pub skill_index: &'a str,
    /// The thumbnail template when this agent makes the thumbnail; None when another agent or a frame does.
    pub thumbnail_rules: Option<&'a str>,
    /// Ask for the best vertical moment, so one 16:9 master also feeds Shorts, TikTok and Reels.
    pub pick_short_clip: bool,
}

/// The brief every agent gets around the user's idea. The skill index lists every installed skill,
/// so the agent picks and combines them itself, even agents that do not load skill folders natively.
pub fn agent_brief(b: &Brief) -> String {
    let stem = b.out_rel.trim_end_matches(".mp4");
    let size = if b.vertical { " --width=1080 --height=1920" } else { "" };
    let clip = if b.pick_short_clip { SHORT_CLIP_SPEC } else { "" };
    let thumbnail = b
        .thumbnail_rules
        .map(|rules| format!("\n\nLast, make the thumbnail and save it to {stem}.thumb.jpg (for Remotion, a still such as `npx remotion still Generated {stem}.thumb.jpg --frame=45`):\n{}", rules.trim()))
        .unwrap_or_default();
    format!(
        "You are in a video workspace. It is a Remotion project: src/Root.tsx registers the composition \"Generated\" \
         from src/Generated.tsx.\n\n\
         {series}\
         Make this video: {idea}\n\n\
         {resources}\
         {template}\n\n\
         Video skills are installed in .claude/skills (each folder has a SKILL.md). Read the idea and the style it asks for, \
         then choose the skills that fit best and combine them when that helps (for example one for the look, one for \
         narration or captions, Remotion or HyperFrames for rendering). Open each chosen SKILL.md and follow it. \
         Say which skills you used and why. For any voiceover or narration, use Pocket TTS (installed, runs on the CPU): \
         `pocket-tts generate --text \"...\" --voice alba --output-path voice.wav`, choosing one voice for the whole video \
         (English: alba, marius, jean, anna, charles, eve, george, paul) and generating scene by scene; use it even when \
         a skill suggests another TTS engine. For sound, use the audio skills: earshot to make, pick and check sounds \
         (its `earshot` command is installed), foley for free CC0 sound effects from the Openverse API, real-sfx to \
         place real recordings on the exact frame; check the final mix with earshot. Skip any skill that needs a paid \
         service or an API key that is not already set up on this machine, and use a free skill instead.\n\n\
         {reuse}\n\n\
         Installed skills:\n{skills}\n\
         When you finish, the final MP4 must exist at {out} (create folders as needed). \
         For Remotion that is `npx remotion render Generated {out}`{size}. \
         Then write the YouTube upload metadata to {stem}.youtube.json: {spec}{clip}{thumbnail}\n\
         Work without asking questions; choose sensible defaults and say what you chose.",
        idea = b.idea,
        series = b.series_context.map(|c| format!("{c}\n\n")).unwrap_or_default(),
        resources = if b.resources.is_empty() { String::new() } else { format!("{}\n", b.resources.trim()) + "\n" },
        template = b.template.trim(),
        skills = b.skill_index,
        out = b.out_rel,
        spec = METADATA_SPEC,
        reuse = REUSE_RULES,
    )
}

/// How agents may put real YouTube footage in a video: only Creative Commons uploads, checked by yt-dlp's
/// license field (a title saying "no copyright" proves nothing), downloaded into public/ and credited.
pub const REUSE_RULES: &str = "Real footage from YouTube: you may download a YouTube video and show its footage only \
     when it is free to reuse. Find such videos with YouTube's Creative Commons filter: `yt-dlp --flat-playlist \
     --playlist-end 10 --print \"%(id)s|%(title)s|%(duration)s\" \"https://www.youtube.com/results?search_query=WORDS+JOINED+BY+PLUS&sp=EgIwAQ%253D%253D\"`. \
     Check every video before you use it: `yt-dlp --js-runtimes node --skip-download --print \"%(license)s|%(uploader)s|%(title)s\" URL` \
     must print a Creative Commons license (\"Creative Commons Attribution license (reuse allowed)\"). Anything else, \
     including NA, is copyrighted: you may study it but never show it, and a title or description saying \"no copyright\" \
     or \"free to use\" does not count. Download allowed videos with `yt-dlp --js-runtimes node -f \"bv*[height<=1080]+ba/b\" \
     --merge-output-format mp4 -o \"public/footage/NAME.%(ext)s\" URL` (Remotion reads them with staticFile(\"footage/NAME.mp4\")), \
     use only the parts you need, and credit each one in the description as `Footage: TITLE by UPLOADER (URL), CC BY`.";

/// One message in a chat about a video, for the brief's conversation history.
#[derive(serde::Deserialize, Debug, Clone)]
pub struct ChatTurn {
    /// "user" or "agent"
    pub role: String,
    pub text: String,
}

/// The brief for one chat message about a video: what the creator asked, the conversation so far,
/// and where a changed video goes (never over the input).
fn chat_past(history: &[ChatTurn]) -> String {
    // shortcut: only the last 12 turns travel, so very long chats lose their opening; summarise if that bites.
    let past: Vec<String> = history.iter().rev().take(12).rev().map(|t| format!("{}: {}", if t.role == "user" { "Creator" } else { "You" }, t.text.trim())).collect();
    if past.is_empty() { "(this is the first message)".to_string() } else { past.join("\n") }
}

pub fn chat_brief(video: &str, out_rel: &str, message: &str, history: &[ChatTurn], skill_index: &str) -> String {
    let past = chat_past(history);
    format!(
        "You are a video editor working with a creator in a chat. You are in their video studio workspace (a Remotion \
         project with ffmpeg, the pocket-tts voice and the earshot sound tools installed).\n\n\
         The video you are working on: {video}\n\n\
         The conversation so far:\n{past}\n\n\
         The creator now says: {message}\n\n\
         If they ask for a change, make it and write the new video to {out_rel} (create folders as needed). Never \
         overwrite the video you were given. Keep everything they did not ask to change exactly as it is. Prefer \
         ffmpeg for simple edits (trims, crops, speed, volume, format); use Remotion and the skills below for \
         captions, graphics, titles and anything drawn. For narration use pocket-tts.\n\
         If they only ask a question about the video, look at it (pull frames with ffmpeg, check sound with earshot), \
         answer, and do not write a video.\n\
         Finish with a short, plain reply to the creator: what you did or found, in two or three sentences.\n\n\
         {REUSE_RULES}\n\n\
         Installed skills:\n{skill_index}\n\
         Work without asking questions; if something is unclear, choose the most likely meaning and say which."
    )
}

/// Skills plan mode leans on: research what works, study reference videos, then package and script.
pub const PLAN_SKILLS: &[&str] = &["search-youtube", "yt-viral", "extract-frames", "reverse-any-video", "style-sampling",
    "yt-plan", "yt-script", "yt-package", "yt-seo", "yt-shorts", "yt-chapters", "yt-retention", "yt-audit"];

/// The brief for a plan-mode chat message: research first (search, transcripts, reference downloads), make no
/// video, and write a plan good enough to paste into Create as the idea.
pub fn plan_brief(video: Option<&str>, plan_rel: &str, refs_rel: &str, message: &str, history: &[ChatTurn], skill_index: &str) -> String {
    let past = chat_past(history);
    let video = video.map(|v| format!("The creator's own video, for context: {v}\n\n")).unwrap_or_default();
    format!(
        "You are a YouTube strategist and video researcher planning a video with a creator in a chat. You are in \
         their video studio workspace; yt-dlp, ffmpeg and earshot are on PATH. This is plan mode: research and \
         plan only, do not make or render a video.\n\n\
         {video}The conversation so far:\n{past}\n\n\
         The creator now says: {message}\n\n\
         Research before you plan. Use these skills where they fit: {}. Find what already works on the topic \
         (search YouTube with yt-dlp, rank videos by how far they beat their own channel, read their transcripts). \
         When a reference video is worth studying closely, download it with yt-dlp into {refs_rel}/ (720p or less, \
         at most 5 videos) and pull its frames, pacing and hook. Learn from copyrighted videos and say what to do \
         better, but plan to show only footage that passes the reuse check below.\n\n\
         {REUSE_RULES}\n\n\
         Write the plan in Markdown to {plan_rel}: the angle and why it can beat what exists (cite the videos you \
         studied with links), 3 title and thumbnail pairings, the hook options with the best one marked, a scene by \
         scene script with on-screen visuals, the style (look, pacing, music, sound), a Shorts cut, and the \
         description with chapters. If real footage would help, list the Creative Commons videos you checked (link, \
         license, uploader, which seconds to use and where) so the video can include them. Write it so it can be \
         pasted into a video generator as the brief.\n\
         Finish with a short, plain reply to the creator: the angle and the top title, in two or three sentences.\n\n\
         Installed skills:\n{skill_index}\n\
         Work without asking questions; if something is unclear, choose the most likely meaning and say which.",
        PLAN_SKILLS.join(", ")
    )
}

/// The brief for a separate thumbnail agent, run after the video exists.
pub fn thumbnail_brief(template: &str, video_rel: &str, title: &str, resources: &str) -> String {
    let stem = video_rel.trim_end_matches(".mp4");
    format!(
        "{}\n\nThe video is {video_rel} in this folder. Its title is \"{title}\". \
         Save the thumbnail to {stem}.thumb.jpg. Work without asking questions.\n\n{}",
        template.trim(),
        resources.trim()
    )
}

const SHORT_CLIP_SPEC: &str = " Add \"short_clip\": {\"start\": seconds, \"end\": seconds} marking the single best \
     self-contained 20 to 60 second moment, one that hooks in its first two seconds; it is cut into the vertical \
     version for Shorts, TikTok and Reels without generating anything new.";

/// What a good upload needs, shared by the agent brief and the Ollama follow-up.
pub const METADATA_SPEC: &str = "a JSON object with \"title\" (under 70 characters, specific and curious, no clickbait \
     lies), \"description\" (a two-line hook, a short summary, then chapters as `0:00 Title` lines starting at 0:00, \
     then 3 hashtags), \"tags\" (an array of 8 to 15 search phrases, under 450 characters in total), \"privacy\": \
     \"private\", \"made_for_kids\": false, and \"synthetic\": true only if it shows realistic people, places or \
     events that did not happen, otherwise false.";

/// System prompt for chat models, which cannot run tools: they return one Remotion file.
pub fn remotion_system_prompt(skills_dir: &Path) -> String {
    let mut prompt = String::from(
        "You write one Remotion v4 React component file in TypeScript. Reply with a single ```tsx code block and nothing else.\n\
         The file must `export const durationInFrames = <number>;` (30 fps) and `export const Generated: React.FC = () => ...`.\n\
         Import only from \"react\" and \"remotion\" (AbsoluteFill, Sequence, Series, useCurrentFrame, useVideoConfig, interpolate, spring, Easing, Img, OffthreadVideo, Audio, staticFile). Load attached files with staticFile().\n\
         Size everything from width and height in useVideoConfig so it works at 1920x1080 and 1080x1920. \
         No network assets or network fonts; only the attached files listed in the request. Make it a polished animated video: clear scenes, readable type, smooth easing.\n",
    );
    if let Ok(guide) = std::fs::read_to_string(skills_dir.join("remotion-best-practices").join("SKILL.md")) {
        prompt.push_str("\nRemotion best practices:\n");
        prompt.push_str(&guide);
    }
    prompt
}

const OLLAMA: &str = "http://127.0.0.1:11434";

/// One chat turn with a local Ollama model through its OpenAI-compatible route.
pub fn ollama_chat(model: &str, system: &str, user: &str) -> Result<String, String> {
    let req = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(600))
        .build()
        .map_err(|e| e.to_string())?
        .post(format!("{OLLAMA}/v1/chat/completions"))
        .json(&json!({
            "model": model,
            "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}],
        }));
    let res = req.send().map_err(|e| e.to_string())?;
    let status = res.status();
    let body: serde_json::Value = res.json().map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!("{status}: {body}"));
    }
    body["choices"][0]["message"]["content"]
        .as_str()
        .map(String::from)
        .ok_or_else(|| format!("no message in response: {body}"))
}

/// Pulls the first fenced code block out of a model reply, or the whole reply if it has none.
pub fn extract_code(reply: &str) -> String {
    let Some(start) = reply.find("```") else { return reply.trim().to_string() };
    let after = &reply[start + 3..];
    let body = after.split_once('\n').map(|(_, rest)| rest).unwrap_or(after);
    body.split("```").next().unwrap_or(body).trim().to_string()
}

/// Models served by a local Ollama, if it is running.
pub fn ollama_models() -> Vec<String> {
    let Ok(client) = reqwest::blocking::Client::builder().timeout(std::time::Duration::from_millis(800)).build() else {
        return vec![];
    };
    client
        .get(format!("{OLLAMA}/api/tags"))
        .send()
        .and_then(|r| r.json::<serde_json::Value>())
        .map(|v| {
            v["models"].as_array().into_iter().flatten().filter_map(|m| m["name"].as_str().map(String::from)).collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_brief_carries_the_request_history_and_output() {
        let history = vec![
            ChatTurn { role: "user".into(), text: "make it vertical".into() },
            ChatTurn { role: "agent".into(), text: "Done, cropped to 9:16.".into() },
        ];
        let b = chat_brief("/v/in.mp4", "renders/chat-1-v2.mp4", "add captions", &history, "- remotion-captions: captions\n");
        assert!(b.contains("The video you are working on: /v/in.mp4") && b.contains("renders/chat-1-v2.mp4"));
        assert!(b.contains("Creator: make it vertical\nYou: Done, cropped to 9:16.") && b.contains("The creator now says: add captions"));
        assert!(b.contains("Never overwrite the video you were given"));
        assert!(chat_brief("a", "b", "c", &[], "").contains("(this is the first message)"));
    }

    #[test]
    fn thumbnail_brief_names_the_video_and_output() {
        let b = thumbnail_brief("# Thumbnail", "renders/v.mp4", "Black holes", "Resources: product.jpg");
        assert!(b.starts_with("# Thumbnail") && b.contains("renders/v.thumb.jpg") && b.contains("\"Black holes\"") && b.ends_with("Resources: product.jpg"));
    }

    #[test]
    fn reads_account_email() {
        assert_eq!(email_from(r#"{"oauthAccount":{"emailAddress":"a@b.c"}}"#).as_deref(), Some("a@b.c"));
        assert_eq!(email_from("{}"), None);
        assert_eq!(email_from("not json"), None);
    }

    #[test]
    fn extracts_fenced_code() {
        assert_eq!(extract_code("Here:\n```tsx\nconst a = 1;\n```\nDone"), "const a = 1;");
        assert_eq!(extract_code("```\nx\n```"), "x");
        assert_eq!(extract_code("plain"), "plain");
    }

    #[test]
    fn agent_args_add_model_and_reject_unknown() {
        let a = agent_args("codex", "hi", Some("gpt-5")).unwrap();
        assert_eq!(a[..5], ["exec", "--json", "-s", "workspace-write", "--skip-git-repo-check"]);
        assert_eq!(a[a.len() - 2..], ["--model", "gpt-5"]);
        assert_eq!(agent_args("claude", "hi", Some(" ")).unwrap()[3..], ["--output-format", "stream-json", "--verbose"]);
        assert!(agent_args("nope", "hi", None).is_none());
        assert_eq!(agent_args("cursor", "hi", None).unwrap(), ["-p", "hi", "--force"]);
        assert_eq!(agent_args("antigravity", "hi", Some("gemini-4")).unwrap()[..2], ["-p", "hi"]);
        assert!(agent_args("antigravity", "hi", None).unwrap().contains(&"stream-json".to_string()));
    }

    #[test]
    fn brief_mentions_output_and_size() {
        let mut brief = Brief {
            idea: "cats",
            series_context: None,
            resources: "",
            template: "# Short-form video",
            vertical: true,
            out_rel: "renders/x.mp4",
            skill_index: "- onetake: one continuous camera\n",
            thumbnail_rules: Some("# Thumbnail rules"),
            pick_short_clip: false,
        };
        let b = agent_brief(&brief);
        assert!(b.contains("- onetake:") && b.contains("renders/x.mp4") && b.contains("--height=1920"));
        assert!(b.contains("# Short-form video") && b.contains("renders/x.youtube.json") && b.contains("renders/x.thumb.jpg"));
        assert!(b.contains("# Thumbnail rules"));
        assert!(b.contains("pocket-tts generate"), "narration goes through Pocket TTS");
        assert!(!b.contains("short_clip"));
        brief.thumbnail_rules = None;
        brief.pick_short_clip = true;
        let b = agent_brief(&brief);
        assert!(!b.contains("x.thumb.jpg") && b.contains("short_clip"));
        brief.series_context = Some("=== SERIES BIBLE ===");
        assert!(agent_brief(&brief).contains("=== SERIES BIBLE ===\n\nMake this video: cats"));
        brief.resources = "Resources the user attached:\n- a.jpg";
        assert!(agent_brief(&brief).contains("Make this video: cats\n\nResources the user attached:\n- a.jpg\n\n"));
    }

    #[test]
    fn plan_brief_names_research_skills_and_paths() {
        let b = plan_brief(None, "chats/x/plan-1.md", "chats/x/refs", "beat the top AI animation videos", &[], "- yt-viral");
        assert!(b.contains("chats/x/plan-1.md") && b.contains("chats/x/refs/") && b.contains("search-youtube") && b.contains("do not make or render"));
        assert!(!b.contains("creator's own video"));
        assert!(plan_brief(Some("/v.mp4"), "p", "r", "m", &[], "").contains("/v.mp4"));
    }

    #[test]
    fn every_agent_brief_carries_the_reuse_check() {
        assert!(REUSE_RULES.contains("%(license)s") && REUSE_RULES.contains("sp=EgIwAQ%253D%253D") && REUSE_RULES.contains("CC BY"));
        assert!(plan_brief(None, "p", "r", "m", &[], "").contains(REUSE_RULES));
        assert!(chat_brief("/v.mp4", "o.mp4", "m", &[], "").contains(REUSE_RULES));
    }
}
