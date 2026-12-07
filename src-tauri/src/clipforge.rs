//! Upload through ClipForge, which already holds the user's YouTube sign-in.
//! ClipForge is sandboxed, so Video Studio copies everything into a request folder inside ClipForge's
//! own container (`Inbox/<id>/`), writes `request.json` last, and activates ClipForge. ClipForge uploads
//! with the connected channel and writes `result.json` beside the request.

use crate::export::{self, Meta};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const BUNDLE_ID: &str = "com.developergoals.Clipper";

fn support() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
        .join("Library/Containers")
        .join(BUNDLE_ID)
        .join("Data/Library/Application Support/ClipForge")
}

/// The connected channel's name, or None when ClipForge is missing or not connected.
pub fn channel() -> Option<String> {
    let state: Value = serde_json::from_str(&fs::read_to_string(support().join("Posting/posting.json")).ok()?).ok()?;
    state["channel"]["title"].as_str().map(String::from)
}

/// Queues an upload and wakes ClipForge. Returns the request id for `result`.
pub fn send(video: &Path, meta: &Meta) -> Result<String, String> {
    let id = send_to(&support().join("Inbox"), video, meta)?;
    std::process::Command::new("open").args(["-b", BUNDLE_ID]).status().map_err(|e| format!("could not open ClipForge: {e}"))?;
    Ok(id)
}

fn send_to(inbox: &Path, video: &Path, meta: &Meta) -> Result<String, String> {
    export::validate(meta)?;
    if !video.is_file() {
        return Err(format!("{} is missing", video.display()));
    }
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let id = format!("vs-{nanos}");
    let folder = inbox.join(&id);
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    fs::copy(video, folder.join("video.mp4")).map_err(|e| format!("copy video: {e}"))?;
    if let Some(thumb) = export::thumbnail(video) {
        let ext = if thumb.extension().is_some_and(|e| e == "png") { "png" } else { "jpg" };
        fs::copy(&thumb, folder.join(format!("thumbnail.{ext}"))).map_err(|e| format!("copy thumbnail: {e}"))?;
    }
    let request = json!({
        "title": meta.title.trim(),
        "description": meta.description,
        "tags": meta.tags,
        "privacy": meta.privacy,
        "madeForKids": meta.made_for_kids,
        "synthetic": meta.synthetic,
    });
    // ClipForge treats request.json as "ready", so it must appear whole.
    let tmp = folder.join("request.json.tmp");
    fs::write(&tmp, request.to_string()).map_err(|e| e.to_string())?;
    fs::rename(&tmp, folder.join("request.json")).map_err(|e| e.to_string())?;
    export::write(video, meta)?; // keep edits for next time
    Ok(id)
}

/// ClipForge's result for a request, once it has one. Finished requests drop their video copy.
pub fn result(id: &str) -> Result<Option<Value>, String> {
    result_in(&support().join("Inbox"), id)
}

fn result_in(inbox: &Path, id: &str) -> Result<Option<Value>, String> {
    if !id.starts_with("vs-") || !id[3..].chars().all(|c| c.is_ascii_digit()) {
        return Err("bad request id".into());
    }
    let folder = inbox.join(id);
    let Ok(text) = fs::read_to_string(folder.join("result.json")) else { return Ok(None) };
    let value: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if matches!(value["status"].as_str(), Some("uploaded" | "failed")) {
        for f in ["video.mp4", "thumbnail.jpg", "thumbnail.png"] {
            let _ = fs::remove_file(folder.join(f));
        }
    }
    Ok(Some(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_a_request_clipforge_can_read_and_cleans_up_after_the_result() {
        let dir = std::env::temp_dir().join(format!("vs-clipforge-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let video = dir.join("v.mp4");
        fs::write(&video, b"mp4").unwrap();
        fs::write(dir.join("v.thumb.jpg"), b"jpg").unwrap();
        let meta = Meta { title: "Hi".into(), privacy: "unlisted".into(), synthetic: true, ..Default::default() };

        let inbox = dir.join("Inbox");
        let id = send_to(&inbox, &video, &meta).unwrap();
        let folder = inbox.join(&id);
        let request: Value = serde_json::from_str(&fs::read_to_string(folder.join("request.json")).unwrap()).unwrap();
        assert_eq!(request["privacy"], "unlisted");
        assert_eq!(request["synthetic"], true);
        assert!(folder.join("video.mp4").is_file() && folder.join("thumbnail.jpg").is_file());
        assert!(!folder.join("request.json.tmp").exists());

        assert_eq!(result_in(&inbox, &id).unwrap(), None);
        fs::write(folder.join("result.json"), r#"{"status":"uploaded","url":"https://youtu.be/x"}"#).unwrap();
        assert_eq!(result_in(&inbox, &id).unwrap().unwrap()["url"], "https://youtu.be/x");
        assert!(!folder.join("video.mp4").exists());
        assert!(result_in(&inbox, "../etc").is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
}
