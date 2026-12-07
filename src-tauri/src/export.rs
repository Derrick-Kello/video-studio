//! Export a finished video with everything YouTube Studio asks for, ready to upload by hand.
//! Agents write the metadata next to each render as `<stem>.youtube.json` and a `<stem>.thumb.jpg`.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Deserialize, Serialize, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Meta {
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    /// "private", "unlisted" or "public"
    pub privacy: String,
    pub made_for_kids: bool,
    /// YouTube's "altered or synthetic content" disclosure.
    pub synthetic: bool,
}

/// (id, name, vertical, longest allowed upload in seconds; 0 = no practical limit)
pub const PLATFORMS: &[(&str, &str, bool, u32)] = &[
    ("youtube", "YouTube", false, 0),
    ("shorts", "YouTube Shorts", true, 180),
    ("tiktok", "TikTok", true, 600),
    ("reels", "Instagram Reels", true, 180),
];

/// How one generation covers every selected platform: the master's shape, and which
/// vertical platforms share a single cut fitted from a 16:9 master (empty when the master is vertical).
#[derive(Debug, PartialEq)]
pub struct Plan {
    pub vertical_master: bool,
    pub vertical_cut_for: Vec<String>,
    /// Longest clip every platform in the cut accepts.
    pub cut_max_secs: u32,
}

pub fn plan(platforms: &[String]) -> Result<Plan, String> {
    if platforms.is_empty() {
        return Err("pick at least one platform".into());
    }
    let mut vertical = vec![];
    let mut cut_max = u32::MAX;
    for id in platforms {
        let (_, _, is_vertical, max) = PLATFORMS.iter().find(|p| p.0 == id).ok_or(format!("unknown platform {id}"))?;
        if *is_vertical {
            vertical.push(id.clone());
            cut_max = cut_max.min(*max);
        }
    }
    let vertical_master = vertical.len() == platforms.len();
    Ok(Plan {
        vertical_master,
        vertical_cut_for: if vertical_master { vec![] } else { vertical },
        cut_max_secs: cut_max.min(180),
    })
}

/// The (start, end) seconds of the vertical cut: the agent's `short_clip` pick, else the opening minute.
pub fn short_clip(video: &Path, max_secs: u32) -> (f64, f64) {
    let picked = fs::read_to_string(sidecar(video))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| Some((v["short_clip"]["start"].as_f64()?, v["short_clip"]["end"].as_f64()?)));
    let (start, end) = match picked {
        Some((s, e)) if s >= 0.0 && e > s => (s, e),
        _ => (0.0, 60.0),
    };
    (start, end.min(start + max_secs as f64))
}

/// YouTube Studio's own limits, checked before export so the paste never bounces.
pub fn validate(meta: &Meta) -> Result<(), String> {
    if meta.title.trim().is_empty() || meta.title.chars().count() > 100 {
        return Err("title must be 1 to 100 characters".into());
    }
    if meta.title.contains(['<', '>']) || meta.description.contains(['<', '>']) {
        return Err("YouTube rejects < and > in titles and descriptions".into());
    }
    if meta.description.len() > 5000 {
        return Err("description is over 5000 bytes".into());
    }
    if meta.tags.iter().map(|t| t.chars().count() + 1).sum::<usize>() > 500 {
        return Err("tags add up to more than 500 characters".into());
    }
    if !["private", "unlisted", "public"].contains(&meta.privacy.as_str()) {
        return Err("visibility must be private, unlisted or public".into());
    }
    Ok(())
}

fn sidecar(video: &Path) -> PathBuf {
    video.with_extension("youtube.json")
}

pub fn thumbnail(video: &Path) -> Option<PathBuf> {
    ["thumb.jpg", "thumb.png", "jpg", "png"].iter().map(|ext| video.with_extension(ext)).find(|p| p.is_file())
}

/// The metadata an agent wrote for this render, if any.
pub fn read(video: &Path) -> Option<Meta> {
    serde_json::from_str(&fs::read_to_string(sidecar(video)).ok()?).ok()
}

pub fn write(video: &Path, meta: &Meta) -> Result<(), String> {
    fs::write(sidecar(video), serde_json::to_string_pretty(meta).unwrap()).map_err(|e| e.to_string())
}

/// A file and folder name from the title: letters, digits, spaces, dashes.
pub fn safe_name(title: &str) -> String {
    let cleaned: String = title.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { ' ' }).collect();
    let name = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let name: String = name.chars().take(80).collect();
    if name.is_empty() { "video".into() } else { name.trim().to_string() }
}

/// Plain-text checklist in the order YouTube Studio's upload screens ask for things.
pub fn sheet(meta: &Meta, video_file: &str, thumb_file: Option<&str>) -> String {
    let yes = |b: bool| if b { "Yes" } else { "No" };
    format!(
        "YOUTUBE UPLOAD SHEET\n\
         ====================\n\n\
         1. Open https://studio.youtube.com, click Create > Upload videos, and choose: {video_file}\n\n\
         2. Details\n\n\
         Title ({count}/100):\n{title}\n\n\
         Description:\n{description}\n\n\
         Thumbnail: {thumb}\n\n\
         Audience > Made for kids: {kids}\n\n\
         Show more > Altered content (realistic AI-generated or altered): {synthetic}\n\n\
         Show more > Tags:\n{tags}\n\n\
         3. Video elements: optional (end screen, cards).\n\n\
         4. Visibility: {privacy}\n",
        count = meta.title.chars().count(),
        title = meta.title.trim(),
        description = meta.description.trim(),
        thumb = thumb_file.map(|t| format!("upload {t}")).unwrap_or_else(|| "none exported; pick a frame in Studio".into()),
        kids = yes(meta.made_for_kids),
        synthetic = yes(meta.synthetic),
        tags = if meta.tags.is_empty() { "(none)".into() } else { meta.tags.join(", ") },
        privacy = meta.privacy,
    )
}

/// Copies the video and thumbnail into `<folder>/<title>/` with the upload sheet and metadata. Returns that folder.
pub fn export(video: &Path, folder: &Path, meta: &Meta) -> Result<PathBuf, String> {
    validate(meta)?;
    if !video.is_file() {
        return Err(format!("{} is missing", video.display()));
    }
    let name = safe_name(&meta.title);
    let out = folder.join(&name);
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let ext = video.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
    let video_file = format!("{name}.{ext}");
    fs::copy(video, out.join(&video_file)).map_err(|e| format!("copy video: {e}"))?;
    let thumb_file = match thumbnail(video) {
        Some(t) => {
            let file = format!("thumbnail.{}", t.extension().and_then(|e| e.to_str()).unwrap_or("jpg"));
            fs::copy(&t, out.join(&file)).map_err(|e| format!("copy thumbnail: {e}"))?;
            Some(file)
        }
        None => None,
    };
    fs::write(out.join("upload-sheet.txt"), sheet(meta, &video_file, thumb_file.as_deref())).map_err(|e| e.to_string())?;
    fs::write(out.join("metadata.json"), serde_json::to_string_pretty(meta).unwrap()).map_err(|e| e.to_string())?;
    write(video, meta)?; // keep edits for the next export
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(title: &str) -> Meta {
        Meta { title: title.into(), privacy: "unlisted".into(), tags: vec!["space".into()], ..Default::default() }
    }

    #[test]
    fn validates_youtube_limits() {
        assert!(validate(&meta("Hello")).is_ok());
        assert!(validate(&meta("")).is_err());
        assert!(validate(&meta(&"a".repeat(101))).is_err());
        assert!(validate(&meta("a <b>")).is_err());
        assert!(validate(&Meta { privacy: "secret".into(), ..meta("ok") }).is_err());
        assert!(validate(&Meta { tags: vec!["x".repeat(30); 20], ..meta("ok") }).is_err());
    }

    #[test]
    fn plans_one_master_and_one_shared_vertical_cut() {
        let ids = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let p = plan(&ids(&["youtube", "shorts", "tiktok"])).unwrap();
        assert!(!p.vertical_master);
        assert_eq!(p.vertical_cut_for, ids(&["shorts", "tiktok"]));
        assert_eq!(p.cut_max_secs, 180);
        let p = plan(&ids(&["tiktok", "reels"])).unwrap();
        assert!(p.vertical_master && p.vertical_cut_for.is_empty());
        assert!(!plan(&ids(&["youtube"])).unwrap().vertical_master);
        assert!(plan(&[]).is_err() && plan(&ids(&["myspace"])).is_err());
    }

    #[test]
    fn short_clip_uses_the_agents_pick_within_limits() {
        let dir = std::env::temp_dir().join(format!("vs-clip-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let video = dir.join("v.mp4");
        assert_eq!(short_clip(&video, 180), (0.0, 60.0));
        fs::write(dir.join("v.youtube.json"), r#"{"short_clip":{"start":30,"end":400}}"#).unwrap();
        assert_eq!(short_clip(&video, 180), (30.0, 210.0));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn names_are_filesystem_safe() {
        assert_eq!(safe_name("Black Holes: How?! / Part 1"), "Black Holes How Part 1");
        assert_eq!(safe_name("???"), "video");
    }

    #[test]
    fn exports_video_thumbnail_sheet_and_reads_sidecar() {
        let dir = std::env::temp_dir().join(format!("vs-export-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let video = dir.join("video-1.mp4");
        fs::write(&video, b"mp4").unwrap();
        fs::write(dir.join("video-1.thumb.jpg"), b"jpg").unwrap();
        fs::write(dir.join("video-1.youtube.json"), r#"{"title":"Black holes","tags":["space"]}"#).unwrap();
        assert_eq!(read(&video).unwrap().title, "Black holes");

        let out = export(&video, &dir.join("out"), &meta("Black holes")).unwrap();
        assert!(out.join("Black holes.mp4").is_file() && out.join("thumbnail.jpg").is_file());
        let sheet = fs::read_to_string(out.join("upload-sheet.txt")).unwrap();
        assert!(sheet.contains("Title (11/100):\nBlack holes") && sheet.contains("upload thumbnail.jpg") && sheet.contains("Visibility: unlisted"));
        fs::remove_dir_all(&dir).unwrap();
    }
}
