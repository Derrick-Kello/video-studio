//! Raw footage a creator recorded: find the pauses with FFmpeg's silencedetect and keep only the talking,
//! with a little air at each edge so words are never clipped. No AI involved, so it costs no quota.

use serde::Deserialize;

/// What the creator wants done to their footage.
#[derive(Deserialize, Debug, Clone, Default)]
#[serde(default)]
pub struct FootageEdit {
    /// The recordings, in order.
    pub files: Vec<String>,
    pub cut_pauses: bool,
    /// Tight cuts every breath; natural keeps a relaxed rhythm.
    pub tight: bool,
    pub captions: bool,
    pub graphics: bool,
    pub sound: bool,
    /// Extra notes for the editor ("punch in on the jokes", "keep the intro").
    pub notes: String,
}

impl FootageEdit {
    /// True when only FFmpeg work is asked for, so no agent needs to run.
    pub fn cut_only(&self) -> bool {
        !(self.captions || self.graphics || self.sound) && self.notes.trim().is_empty()
    }
}

/// (noise floor, shortest pause that counts in seconds, air kept at each edge in seconds)
pub fn settings(tight: bool) -> (&'static str, f64, f64) {
    if tight { ("-32dB", 0.35, 0.08) } else { ("-35dB", 0.7, 0.2) }
}

/// The arguments that make ffmpeg print every silence to stderr.
pub fn detect_args(input: &str, tight: bool) -> Vec<String> {
    let (noise, min, _) = settings(tight);
    ["-hide_banner", "-nostats", "-i", input, "-af", &format!("silencedetect=noise={noise}:d={min}"), "-f", "null", "-"]
        .map(String::from)
        .to_vec()
}

/// Silences (start, end) from silencedetect's stderr. A silence still open at the end runs to `duration`.
pub fn parse_silences(stderr: &str, duration: f64) -> Vec<(f64, f64)> {
    let num = |line: &str, key: &str| -> Option<f64> {
        line.split(key).nth(1)?.split_whitespace().next()?.trim_end_matches('|').parse().ok()
    };
    let mut out = vec![];
    let mut open: Option<f64> = None;
    for line in stderr.lines() {
        if let Some(s) = num(line, "silence_start: ") {
            open = Some(s.max(0.0));
        } else if let Some(e) = num(line, "silence_end: ") {
            out.push((open.take().unwrap_or(0.0), e));
        }
    }
    if let Some(s) = open {
        out.push((s, duration));
    }
    out
}

/// The parts to keep: everything except each silence, minus `pad` of air left at both of its edges.
pub fn keep_ranges(duration: f64, silences: &[(f64, f64)], pad: f64) -> Vec<(f64, f64)> {
    let mut keep = vec![];
    let mut from = 0.0;
    for &(s, e) in silences {
        let (cut_from, cut_to) = (if s <= 0.0 { 0.0 } else { s + pad }, if e >= duration { duration } else { e - pad });
        if cut_to - cut_from < 0.05 {
            continue;
        }
        if cut_from - from > 0.05 {
            keep.push((from, cut_from));
        }
        from = cut_to;
    }
    if duration - from > 0.05 {
        keep.push((from, duration));
    }
    keep
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "[silencedetect @ 0x1] silence_start: 0\n\
        [silencedetect @ 0x1] silence_end: 1.5 | silence_duration: 1.5\n\
        frame= 10 fps=0.0\n\
        [silencedetect @ 0x1] silence_start: 10.25\n\
        [silencedetect @ 0x1] silence_end: 13.75 | silence_duration: 3.5\n\
        [silencedetect @ 0x1] silence_start: 28.4\n";

    #[test]
    fn parses_silences_including_one_open_at_the_end() {
        assert_eq!(parse_silences(LOG, 30.0), [(0.0, 1.5), (10.25, 13.75), (28.4, 30.0)]);
        assert!(parse_silences("no silences here", 5.0).is_empty());
    }

    #[test]
    fn keeps_the_talking_with_air_around_it() {
        let keep = keep_ranges(30.0, &parse_silences(LOG, 30.0), 0.2);
        // Leading and trailing silence go completely; the middle pause keeps 0.2s on each side.
        assert_eq!(keep.len(), 2);
        assert!((keep[0].0 - 1.3).abs() < 1e-9 && (keep[0].1 - 10.45).abs() < 1e-9);
        assert!((keep[1].0 - 13.55).abs() < 1e-9 && (keep[1].1 - 28.6).abs() < 1e-9);
        assert_eq!(keep_ranges(10.0, &[], 0.2), [(0.0, 10.0)]);
        // A pause shorter than the air on both sides is left alone.
        assert_eq!(keep_ranges(10.0, &[(4.0, 4.3)], 0.2), [(0.0, 10.0)]);
    }

    #[test]
    fn cut_only_when_nothing_needs_an_agent() {
        let mut e = FootageEdit { cut_pauses: true, ..Default::default() };
        assert!(e.cut_only());
        e.captions = true;
        assert!(!e.cut_only());
        assert_eq!(detect_args("a.mp4", true)[5], "silencedetect=noise=-32dB:d=0.35");
    }
}
