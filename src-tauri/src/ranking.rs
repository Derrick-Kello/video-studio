//! Ranking videos: the trending "Ranking the funniest..." countdown. Clips come from links (TikTok,
//! YouTube, anything yt-dlp reads) or files, each gets a short Pocket TTS line ("Number 3."), and an
//! app-owned Remotion composition draws the format. No agent runs, so a ranking costs no AI usage.

use serde::Deserialize;
use serde_json::{json, Value};

/// Longest clip kept when no end time is given; ranking reels move fast.
pub const DEFAULT_CLIP_SECONDS: f64 = 8.0;

#[derive(Deserialize, Debug, Clone)]
pub struct RankItem {
    /// A link (https://...) or a local file path.
    pub source: String,
    #[serde(default)]
    pub label: String,
    pub start: Option<f64>,
    pub end: Option<f64>,
}

#[derive(Deserialize, Debug)]
pub struct RankingRequest {
    pub title: String,
    /// Best first: items[0] is #1. The video counts down, so it plays last.
    pub items: Vec<RankItem>,
    pub vertical: bool,
    #[serde(default = "default_voice")]
    pub voice: String,
}

fn default_voice() -> String {
    "alba".into()
}

pub fn is_link(source: &str) -> bool {
    let s = source.trim().to_ascii_lowercase();
    s.starts_with("https://") || s.starts_with("http://")
}

pub fn validate(r: &RankingRequest) -> Result<(), String> {
    if r.title.trim().is_empty() {
        return Err("give the ranking a title, like \"the funniest cat fails\"".into());
    }
    if !(2..=10).contains(&r.items.len()) {
        return Err("a ranking needs 2 to 10 clips".into());
    }
    if r.voice.is_empty() || !r.voice.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Err("pick a voice from the list".into());
    }
    for (i, it) in r.items.iter().enumerate() {
        if it.source.trim().is_empty() {
            return Err(format!("#{} has no link or file", i + 1));
        }
        if let (Some(s), Some(e)) = (it.start, it.end) {
            if s < 0.0 || e <= s {
                return Err(format!("#{}: the end time must come after the start", i + 1));
            }
        }
    }
    Ok(())
}

/// The part of a clip to use: its start (default 0) to its end (default start + 8s), inside the clip.
pub fn clip_window(start: Option<f64>, end: Option<f64>, duration: f64) -> (f64, f64) {
    let s = start.unwrap_or(0.0).clamp(0.0, (duration - 0.5).max(0.0));
    let e = end.unwrap_or(s + DEFAULT_CLIP_SECONDS).min(duration);
    (s, if e > s { e } else { duration })
}

/// What the voice says: the intro, then one line per rank, best first (index 0 is #1).
pub fn voice_lines(r: &RankingRequest) -> (String, Vec<String>) {
    let intro = format!("Ranking {}.", r.title.trim().trim_end_matches('.'));
    let lines = r
        .items
        .iter()
        .enumerate()
        .map(|(i, it)| {
            let label = it.label.trim().trim_end_matches('.');
            if label.is_empty() { format!("Number {}.", i + 1) } else { format!("Number {}. {label}.", i + 1) }
        })
        .collect();
    (intro, lines)
}

/// yt-dlp's `--print after_move:%(filepath)s|%(uploader)s|%(duration)s` line -> (path, uploader, seconds).
pub fn parse_download(line: &str) -> Option<(String, String, f64)> {
    let mut parts = line.trim().rsplitn(3, '|');
    let duration = parts.next()?.trim().parse().unwrap_or(0.0);
    let uploader = parts.next()?.trim().to_string();
    let path = parts.next()?.trim().to_string();
    (!path.is_empty()).then(|| (path, if uploader == "NA" { String::new() } else { uploader }, duration))
}

/// One prepared clip, best first like the request.
pub struct Clip {
    /// Path for Remotion's staticFile(), relative to public/.
    pub src: String,
    pub seconds: f64,
    pub label: String,
    pub credit: String,
    pub voice: String,
    pub voice_seconds: f64,
}

/// The Ranking composition's props. Clips play as a countdown, last rank first.
pub fn props(title: &str, vertical: bool, intro_voice: &str, intro_seconds: f64, clips: &[Clip]) -> Value {
    let n = clips.len();
    let played: Vec<Value> = clips
        .iter()
        .enumerate()
        .rev()
        .map(|(i, c)| {
            json!({
                "rank": i + 1,
                "src": c.src,
                "seconds": c.seconds,
                "label": c.label,
                "credit": c.credit,
                "voice": c.voice,
                "voiceSeconds": c.voice_seconds,
            })
        })
        .collect();
    json!({
        "title": title.trim(),
        "vertical": vertical,
        "count": n,
        "introVoice": intro_voice,
        "introSeconds": intro_seconds,
        "clips": played,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(n: usize) -> RankingRequest {
        RankingRequest {
            title: "the funniest cat fails".into(),
            items: (0..n).map(|i| RankItem { source: format!("https://tiktok.com/@a/video/{i}"), label: if i == 0 { "The jump".into() } else { String::new() }, start: None, end: None }).collect(),
            vertical: true,
            voice: "alba".into(),
        }
    }

    #[test]
    fn validates_rankings() {
        assert!(validate(&req(3)).is_ok());
        assert!(validate(&req(1)).is_err() && validate(&req(11)).is_err());
        let mut r = req(3);
        r.items[1].start = Some(5.0);
        r.items[1].end = Some(2.0);
        assert!(validate(&r).is_err());
        let mut r = req(3);
        r.voice = "../x".into();
        assert!(validate(&r).is_err());
        assert!(is_link(" HTTPS://youtu.be/x") && !is_link("/Users/me/clip.mp4"));
    }

    #[test]
    fn voice_lines_count_down_with_labels() {
        let (intro, lines) = voice_lines(&req(3));
        assert_eq!(intro, "Ranking the funniest cat fails.");
        assert_eq!(lines, ["Number 1. The jump.", "Number 2.", "Number 3."]);
    }

    #[test]
    fn clip_windows_default_to_eight_seconds_inside_the_clip() {
        assert_eq!(clip_window(None, None, 30.0), (0.0, 8.0));
        assert_eq!(clip_window(Some(4.0), None, 9.0), (4.0, 9.0));
        assert_eq!(clip_window(Some(2.0), Some(5.5), 30.0), (2.0, 5.5));
        assert_eq!(clip_window(Some(50.0), None, 6.0), (5.5, 6.0));
    }

    #[test]
    fn parses_ytdlp_output_and_plays_the_countdown_last_rank_first() {
        assert_eq!(parse_download("/tmp/a|b.mp4|jawed|19\n"), Some(("/tmp/a|b.mp4".into(), "jawed".into(), 19.0)));
        assert_eq!(parse_download("/tmp/x.mp4|NA|NA"), Some(("/tmp/x.mp4".into(), String::new(), 0.0)));
        assert_eq!(parse_download("garbage"), None);
        let clip = |r: u32| Clip { src: format!("c{r}.mp4"), seconds: 3.0, label: String::new(), credit: String::new(), voice: format!("v{r}.wav"), voice_seconds: 1.0 };
        let p = props("cats", true, "intro.wav", 1.5, &[clip(1), clip(2), clip(3)]);
        let ranks: Vec<u64> = p["clips"].as_array().unwrap().iter().map(|c| c["rank"].as_u64().unwrap()).collect();
        assert_eq!(ranks, [3, 2, 1]);
        assert_eq!(p["count"], 3);
    }
}
