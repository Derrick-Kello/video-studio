//! The manual editor's timeline: an ordered list of segments, each a time range of some video,
//! rendered into one file at a fixed frame size. Clips that differ in size are letterboxed, and
//! clips without sound get matching silence, so any mix of renders and footage joins cleanly.

use serde::Deserialize;
use std::path::Path;

#[derive(Deserialize, Debug, Clone)]
pub struct Segment {
    pub input: String,
    pub start: f64,
    pub end: f64,
}

/// ffmpeg arguments for the whole timeline. `has_audio` reports whether a file has a sound track.
pub fn args(segments: &[Segment], width: u32, height: u32, out: &Path, has_audio: impl Fn(&str) -> bool) -> Result<Vec<String>, String> {
    if segments.is_empty() {
        return Err("the timeline is empty".into());
    }
    if width == 0 || height == 0 || width % 2 == 1 || height % 2 == 1 {
        return Err("frame size must be even and above zero".into());
    }
    // One input per distinct file, in first-use order.
    let mut files: Vec<&str> = vec![];
    for s in segments {
        if !(s.start >= 0.0 && s.end > s.start) {
            return Err(format!("segment {:.2}s to {:.2}s of {} is empty", s.start, s.end, s.input));
        }
        if !files.contains(&s.input.as_str()) {
            files.push(&s.input);
        }
    }
    let mut graph = String::new();
    let mut pairs = String::new();
    for (i, s) in segments.iter().enumerate() {
        let f = files.iter().position(|x| *x == s.input).unwrap();
        let (a, b) = (s.start, s.end);
        graph += &format!(
            "[{f}:v]trim=start={a:.3}:end={b:.3},setpts=PTS-STARTPTS,scale={width}:{height}:force_original_aspect_ratio=decrease,\
             pad={width}:{height}:(ow-iw)/2:(oh-ih)/2,setsar=1,fps=30[v{i}];"
        );
        if has_audio(&s.input) {
            graph += &format!("[{f}:a]atrim=start={a:.3}:end={b:.3},asetpts=PTS-STARTPTS,aresample=48000,aformat=channel_layouts=stereo[a{i}];");
        } else {
            graph += &format!("aevalsrc=0:channel_layout=stereo:sample_rate=48000:duration={:.3}[a{i}];", b - a);
        }
        pairs += &format!("[v{i}][a{i}]");
    }
    graph += &format!("{pairs}concat=n={}:v=1:a=1[v][a]", segments.len());

    let mut a: Vec<String> = vec!["-hide_banner".into(), "-y".into()];
    for f in &files {
        a.extend(["-i".into(), f.to_string()]);
    }
    a.extend(["-filter_complex".into(), graph, "-map".into(), "[v]".into(), "-map".into(), "[a]".into()]);
    a.extend(["-c:v", "libx264", "-preset", "medium", "-crf", "18", "-pix_fmt", "yuv420p", "-c:a", "aac"].map(String::from));
    a.push(out.to_string_lossy().into_owned());
    Ok(a)
}

/// Whether a file has a sound track, asked of ffprobe.
pub fn probe_has_audio(ffprobe: &str, file: &str) -> bool {
    std::process::Command::new(ffprobe)
        .args(["-v", "error", "-select_streams", "a", "-show_entries", "stream=index", "-of", "csv=p=0", file])
        .output()
        .map(|o| !o.stdout.trim_ascii().is_empty())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(input: &str, start: f64, end: f64) -> Segment {
        Segment { input: input.into(), start, end }
    }

    #[test]
    fn reuses_inputs_and_fills_missing_audio() {
        let segs = [seg("a.mp4", 5.0, 8.0), seg("b.mp4", 0.0, 2.5), seg("a.mp4", 0.0, 1.0)];
        let a = args(&segs, 1920, 1080, Path::new("o.mp4"), |f| f == "a.mp4").unwrap();
        assert_eq!(a.iter().filter(|x| *x == "-i").count(), 2);
        let g = &a[a.iter().position(|x| x == "-filter_complex").unwrap() + 1];
        assert!(g.contains("[0:v]trim=start=5.000:end=8.000") && g.contains("[0:v]trim=start=0.000:end=1.000"));
        assert!(g.contains("aevalsrc=0:channel_layout=stereo:sample_rate=48000:duration=2.500[a1]"));
        assert!(g.ends_with("[v0][a0][v1][a1][v2][a2]concat=n=3:v=1:a=1[v][a]"));
        assert_eq!(a.last().unwrap(), "o.mp4");
    }

    #[test]
    fn rejects_bad_timelines() {
        assert!(args(&[], 1920, 1080, Path::new("o"), |_| true).is_err());
        assert!(args(&[seg("a", 3.0, 3.0)], 1920, 1080, Path::new("o"), |_| true).is_err());
        assert!(args(&[seg("a", 0.0, 1.0)], 1081, 1080, Path::new("o"), |_| true).is_err());
    }
}
