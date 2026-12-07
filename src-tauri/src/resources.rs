//! Files the user attaches to a video: assets the agent must use inside the video (product shots,
//! logos, footage, music) and references it studies for look and pacing. They are copied into the
//! studio's `public/resources/<video>/`, where Remotion's staticFile() and HTML renderers can load them.

use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Deserialize, Debug, Clone)]
pub struct Resource {
    pub path: String,
    /// "asset" (used in the video) or "reference" (studied, not shown)
    pub role: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, PartialEq)]
pub struct Staged {
    /// Path relative to the studio root, e.g. "public/resources/video-1/product.jpg".
    pub rel: String,
    pub kind: &'static str,
    pub asset: bool,
    pub note: String,
    /// Where frames of a reference video go, relative to the studio root.
    pub frames: Option<String>,
}

pub fn kind(path: &Path) -> &'static str {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" | "heic" | "avif" => "image",
        "mp4" | "mov" | "m4v" | "webm" | "mkv" => "video",
        "mp3" | "wav" | "m4a" | "aac" | "flac" | "ogg" => "audio",
        "pdf" | "md" | "txt" | "doc" | "docx" | "json" | "csv" => "document",
        _ => "file",
    }
}

/// (stem, extension) in lowercase letters, digits and dashes, so paths work in code and URLs.
fn clean_name(path: &Path) -> (String, String) {
    let clean = |s: &str| {
        let s: String = s.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        s.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-")
    };
    let stem = clean(path.file_stem().and_then(|s| s.to_str()).unwrap_or(""));
    let ext = clean(path.extension().and_then(|s| s.to_str()).unwrap_or(""));
    (if stem.is_empty() { "file".into() } else { stem }, ext)
}

/// Copies every resource into `public/resources/<job>/` under `root`. Names never collide.
pub fn stage(resources: &[Resource], root: &Path, job: &str) -> Result<Vec<Staged>, String> {
    let rel_dir = format!("public/resources/{job}");
    let dir = root.join(&rel_dir);
    let mut staged: Vec<Staged> = vec![];
    for r in resources {
        let src = PathBuf::from(&r.path);
        if !src.is_file() {
            return Err(format!("attached file is missing: {}", r.path));
        }
        if r.role != "asset" && r.role != "reference" {
            return Err(format!("unknown role {} for {}", r.role, r.path));
        }
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let (stem, ext) = clean_name(&src);
        let dot = if ext.is_empty() { String::new() } else { format!(".{ext}") };
        let mut name = format!("{stem}{dot}");
        let mut n = 2;
        while staged.iter().any(|s| s.rel == format!("{rel_dir}/{name}")) {
            name = format!("{stem}-{n}{dot}");
            n += 1;
        }
        fs::copy(&src, dir.join(&name)).map_err(|e| format!("copy {}: {e}", r.path))?;
        let kind = kind(&src);
        let asset = r.role == "asset";
        let frames = (kind == "video" && !asset).then(|| format!("{rel_dir}/{}-frames", name.trim_end_matches(&dot)));
        staged.push(Staged { rel: format!("{rel_dir}/{name}"), kind, asset, note: r.note.trim().to_string(), frames });
    }
    Ok(staged)
}

/// The prompt section that tells the agent what each file is and how it may use it.
pub fn brief_section(staged: &[Staged]) -> String {
    if staged.is_empty() {
        return String::new();
    }
    let mut s = String::from("Resources the user attached, already copied into this workspace:\n");
    for r in staged {
        let role = if r.asset { "USE IN THE VIDEO" } else { "REFERENCE ONLY" };
        let note = if r.note.is_empty() { String::new() } else { format!(" The user says: \"{}\".", r.note) };
        let how = match (r.asset, r.frames.as_deref()) {
            (true, _) => format!(" In Remotion load it with staticFile(\"{}\").", r.rel.trim_start_matches("public/")),
            (false, Some(frames)) => format!(" Frames to look at are in {frames}/."),
            (false, None) => String::new(),
        };
        s += &format!("- {} ({}, {role}).{note}{how}\n", r.rel, r.kind);
    }
    s += "Rules for resources: open and look at every image and reference frame before you plan. \
          Assets must appear in the video as provided: crop, scale, mask, light and animate them, but never redraw, \
          recolour, distort or invent details of a product, logo or person. References guide look, pacing, typography, \
          colour and mood only: say what you take from each one, and do not put them in the video.\n";
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stages_files_with_safe_unique_names_and_describes_them() {
        let dir = std::env::temp_dir().join(format!("vs-res-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let src = dir.join("in");
        fs::create_dir_all(&src).unwrap();
        fs::create_dir_all(src.join("b")).unwrap();
        fs::write(src.join("Product Shot (Front).JPG"), b"x").unwrap();
        fs::write(src.join("b").join("Product Shot (Front).JPG"), b"y").unwrap();
        fs::write(src.join("style.mov"), b"v").unwrap();
        let res = |p: &str, role: &str, note: &str| Resource { path: src.join(p).to_string_lossy().into(), role: role.into(), note: note.into() };

        let root = dir.join("studio");
        let staged = stage(&[res("Product Shot (Front).JPG", "asset", "front view"), res("b/Product Shot (Front).JPG", "asset", ""), res("style.mov", "reference", "")], &root, "video-1").unwrap();
        assert_eq!(staged[0].rel, "public/resources/video-1/product-shot-front.jpg");
        assert_eq!(staged[1].rel, "public/resources/video-1/product-shot-front-2.jpg");
        assert_eq!(staged[2].frames.as_deref(), Some("public/resources/video-1/style-frames"));
        assert!(root.join(&staged[1].rel).is_file());

        let text = brief_section(&staged);
        assert!(text.contains("product-shot-front.jpg (image, USE IN THE VIDEO). The user says: \"front view\". In Remotion load it with staticFile(\"resources/video-1/product-shot-front.jpg\")"));
        assert!(text.contains("style.mov (video, REFERENCE ONLY). Frames to look at are in public/resources/video-1/style-frames/."));
        assert!(text.contains("never redraw"));
        assert_eq!(brief_section(&[]), "");

        assert!(stage(&[res("missing.png", "asset", "")], &root, "j").is_err());
        assert!(stage(&[res("style.mov", "decor", "")], &root, "j").is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
}
