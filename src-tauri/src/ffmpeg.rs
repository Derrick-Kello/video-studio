//! Video edits as ffmpeg argument lists. Pure, so each edit is testable without running ffmpeg.

use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Deserialize, Debug)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Edit {
    /// Keep the part between two timestamps (seconds or HH:MM:SS).
    Trim { input: String, start: String, end: String },
    /// Join clips end to end, in order.
    Concat { inputs: Vec<String> },
    /// Center-crop to a new aspect ratio, e.g. "9:16" for Shorts.
    Reframe { input: String, aspect: String },
    /// Replace the audio track with a music or voice file.
    Soundtrack { input: String, audio: String },
    /// Add an .srt as a selectable subtitle track (YouTube and players can show it).
    Subtitles { input: String, srt: String },
    /// Grab one frame as a JPEG thumbnail.
    Thumbnail { input: String, at: String },
}

const H264: [&str; 8] = ["-c:v", "libx264", "-preset", "medium", "-crf", "18", "-pix_fmt", "yuv420p"];

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

/// Where the result of an edit goes: next to the renders, named after the first input and the op.
pub fn output_path(edit: &Edit, dir: &Path, stamp: u64) -> PathBuf {
    let (input, tag, ext): (&str, &str, &str) = match edit {
        Edit::Trim { input, .. } => (input, "trim", "mp4"),
        Edit::Concat { inputs } => (inputs.first().map(String::as_str).unwrap_or("clip"), "joined", "mp4"),
        Edit::Reframe { input, aspect, .. } => (input, if aspect == "9:16" { "short" } else { "reframed" }, "mp4"),
        Edit::Soundtrack { input, .. } => (input, "audio", "mp4"),
        Edit::Subtitles { input, .. } => (input, "subs", "mp4"),
        Edit::Thumbnail { input, .. } => (input, "thumb", "jpg"),
    };
    let stem = Path::new(input).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "clip".into());
    dir.join(format!("{stem}-{tag}-{stamp}.{ext}"))
}

fn parse_aspect(aspect: &str) -> Result<(u32, u32), String> {
    let (w, h) = aspect.split_once(':').ok_or("aspect must look like 9:16")?;
    let w: u32 = w.trim().parse().map_err(|_| "bad aspect width")?;
    let h: u32 = h.trim().parse().map_err(|_| "bad aspect height")?;
    if w == 0 || h == 0 {
        return Err("aspect parts must be above zero".into());
    }
    Ok((w, h))
}

/// ffmpeg arguments for an edit. `concat_list` is the path of a file listing the inputs (Concat only).
pub fn args(edit: &Edit, out: &Path, concat_list: Option<&Path>) -> Result<Vec<String>, String> {
    let out = out.to_string_lossy().into_owned();
    let mut a = s(&["-hide_banner", "-y"]);
    match edit {
        Edit::Trim { input, start, end } => {
            a.extend(["-i".into(), input.clone(), "-ss".into(), start.clone(), "-to".into(), end.clone()]);
            a.extend(s(&H264));
            a.extend(s(&["-c:a", "aac"]));
        }
        Edit::Concat { inputs } => {
            if inputs.len() < 2 {
                return Err("pick at least two clips to join".into());
            }
            let list = concat_list.ok_or("missing concat list")?.to_string_lossy().into_owned();
            // shortcut: stream copy needs matching codecs and sizes (true for studio renders); re-encode if mixing sources.
            a.extend(["-f".into(), "concat".into(), "-safe".into(), "0".into(), "-i".into(), list, "-c".into(), "copy".into()]);
        }
        Edit::Reframe { input, aspect } => {
            let (w, h) = parse_aspect(aspect)?;
            // Largest centered w:h box that fits, then scale so the long side is 1920.
            let (ow, oh) = if w >= h { (1920, 1920 * h / w) } else { (1920 * w / h, 1920) };
            let (ow, oh) = (ow / 2 * 2, oh / 2 * 2);
            let vf = format!("crop='min(iw,ih*{w}/{h})':'min(ih,iw*{h}/{w})',scale={ow}:{oh},setsar=1");
            a.extend(["-i".into(), input.clone(), "-vf".into(), vf]);
            a.extend(s(&H264));
            a.extend(s(&["-c:a", "copy"]));
        }
        Edit::Soundtrack { input, audio } => {
            a.extend(["-i".into(), input.clone(), "-i".into(), audio.clone()]);
            a.extend(s(&["-map", "0:v", "-map", "1:a", "-c:v", "copy", "-c:a", "aac", "-shortest"]));
        }
        Edit::Subtitles { input, srt } => {
            a.extend(["-i".into(), input.clone(), "-i".into(), srt.clone()]);
            a.extend(s(&["-map", "0", "-map", "1", "-c", "copy", "-c:s", "mov_text"]));
        }
        Edit::Thumbnail { input, at } => {
            a.extend(["-ss".into(), at.clone(), "-i".into(), input.clone()]);
            a.extend(s(&["-frames:v", "1", "-q:v", "2"]));
        }
    }
    a.push(out);
    Ok(a)
}

/// Fits a clip into a w x h frame without cropping: the whole picture sits centred over a
/// blurred, zoomed copy of itself. Used to turn one 16:9 master into the shared vertical cut.
pub fn fit_args(input: &str, out: &Path, w: u32, h: u32, start: f64, end: f64) -> Vec<String> {
    let vf = format!(
        "[0:v]split=2[bg][fg];[bg]scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h},gblur=sigma=40,eq=brightness=-0.08[b];\
         [fg]scale={w}:{h}:force_original_aspect_ratio=decrease[f];[b][f]overlay=(W-w)/2:(H-h)/2,setsar=1[v]"
    );
    let mut a = s(&["-hide_banner", "-y", "-ss"]);
    a.extend([format!("{start:.3}"), "-to".into(), format!("{end:.3}"), "-i".into(), input.into()]);
    a.extend(["-filter_complex".into(), vf, "-map".into(), "[v]".into(), "-map".into(), "0:a?".into()]);
    a.extend(s(&H264));
    a.extend(s(&["-c:a", "aac", "-r", "30"]));
    a.push(out.to_string_lossy().into_owned());
    a
}

/// Body of the concat demuxer list file.
pub fn concat_list(inputs: &[String]) -> String {
    inputs.iter().map(|p| format!("file '{}'\n", p.replace('\'', "'\\''"))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reframe_to_short_crops_center_and_scales() {
        let e = Edit::Reframe { input: "a.mp4".into(), aspect: "9:16".into() };
        let a = args(&e, Path::new("o.mp4"), None).unwrap();
        let vf = &a[a.iter().position(|x| x == "-vf").unwrap() + 1];
        assert_eq!(vf, "crop='min(iw,ih*9/16)':'min(ih,iw*16/9)',scale=1080:1920,setsar=1");
        assert_eq!(a.last().unwrap(), "o.mp4");
    }

    #[test]
    fn bad_input_is_rejected() {
        assert!(args(&Edit::Reframe { input: "a".into(), aspect: "wide".into() }, Path::new("o"), None).is_err());
        assert!(args(&Edit::Reframe { input: "a".into(), aspect: "0:1".into() }, Path::new("o"), None).is_err());
        assert!(args(&Edit::Concat { inputs: vec!["a".into()] }, Path::new("o"), Some(Path::new("l"))).is_err());
    }

    #[test]
    fn fit_keeps_the_whole_frame_over_a_blurred_fill() {
        let a = fit_args("in.mp4", Path::new("out.mp4"), 1080, 1920, 12.0, 70.5);
        assert_eq!(a[2..7], ["-ss", "12.000", "-to", "70.500", "-i"]);
        let vf = &a[a.iter().position(|x| x == "-filter_complex").unwrap() + 1];
        assert!(vf.contains("crop=1080:1920") && vf.contains("force_original_aspect_ratio=decrease") && vf.contains("overlay"));
        assert!(a.contains(&"0:a?".to_string()) && a.last().unwrap() == "out.mp4");
    }

    #[test]
    fn concat_list_escapes_quotes() {
        assert_eq!(concat_list(&["/a/it's.mp4".into()]), "file '/a/it'\\''s.mp4'\n");
    }

    #[test]
    fn output_names_follow_input_and_op() {
        let e = Edit::Thumbnail { input: "/r/intro.mp4".into(), at: "1".into() };
        assert_eq!(output_path(&e, Path::new("/r"), 7), Path::new("/r/intro-thumb-7.jpg"));
    }
}
