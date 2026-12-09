//! Clips (ported from ClipForge): find the best short clips in a long video from its transcript.
//! A window slides over transcript segments and is scored on its hook, energy, pacing and the chosen goal's
//! keywords; the best windows are snapped to sentence edges, fitted to the target length, and kept only when
//! they do not overlap or repeat a stronger clip. Every score explains itself in a rationale.

use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
pub struct Segment {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Candidate {
    pub start: f64,
    pub end: f64,
    pub hook: String,
    pub excerpt: String,
    pub moment: &'static str,
    pub score: i32,
    pub rationale: String,
}

impl Candidate {
    fn duration(&self) -> f64 {
        self.end - self.start
    }
    fn overlap(&self, other: &Candidate) -> f64 {
        (self.end.min(other.end) - self.start.max(other.start)).max(0.0)
    }
}

// ---------- text analysis ----------

const STOPWORDS: &[&str] = &[
    "a", "about", "after", "again", "all", "also", "am", "an", "and", "any", "are", "as", "at", "be", "because", "been", "before", "being",
    "but", "by", "can", "could", "did", "do", "does", "doing", "don't", "down", "even", "for", "from", "get", "go", "going", "got", "had",
    "has", "have", "he", "her", "here", "him", "his", "how", "i", "i'm", "if", "in", "into", "is", "it", "it's", "its", "just", "know",
    "like", "me", "more", "my", "no", "not", "now", "of", "off", "oh", "ok", "okay", "on", "one", "or", "our", "out", "over", "really",
    "right", "said", "say", "see", "she", "so", "some", "than", "that", "that's", "the", "their", "them", "then", "there", "these", "they",
    "thing", "things", "think", "this", "those", "to", "too", "um", "uh", "up", "very", "was", "we", "well", "were", "what", "when",
    "where", "which", "who", "why", "will", "with", "would", "yeah", "yes", "you", "you're", "your", "gonna", "want", "kind", "lot",
    "way", "mean", "actually", "much", "every", "make",
];
const GENERIC: &[&str] = &[
    "something", "anything", "everything", "nothing", "someone", "people", "thing", "stuff", "really", "episode", "today", "always",
    "never", "maybe", "still", "where", "there", "their", "about", "actually",
];
const HOOK_PHRASES: &[&str] = &[
    "here's", "the secret", "nobody", "never", "the truth", "the problem", "the reason", "what if", "you need", "you have to", "stop",
    "the biggest", "i was wrong", "let me tell you", "the one thing",
];

pub fn words(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty()).map(String::from).collect()
}

fn content_words(text: &str) -> Vec<String> {
    words(text).into_iter().filter(|w| w.chars().count() > 2 && !STOPWORDS.contains(&w.as_str())).collect()
}

/// Jaccard similarity of content words; above about 0.5 two clips say the same thing.
pub fn similarity(a: &str, b: &str) -> f64 {
    let a: std::collections::BTreeSet<String> = content_words(a).into_iter().collect();
    let b: std::collections::BTreeSet<String> = content_words(b).into_iter().collect();
    if a.is_empty() && b.is_empty() {
        return 0.0;
    }
    a.intersection(&b).count() as f64 / a.union(&b).count() as f64
}

pub fn ends_sentence(text: &str) -> bool {
    text.trim().chars().last().is_some_and(|c| ".!?\"".contains(c))
}

fn truncate(text: &str, len: usize) -> String {
    if text.chars().count() <= len {
        return text.to_string();
    }
    let cut: String = text.chars().take(len).collect();
    match cut.rfind(' ') {
        Some(i) => format!("{}…", &cut[..i]),
        None => format!("{cut}…"),
    }
}

pub fn first_sentence(text: &str, max: usize) -> String {
    let t = text.trim();
    let s = match t.find(['.', '!', '?']) {
        Some(i) => &t[..=i],
        None => t,
    };
    truncate(s, max)
}

/// Content words that make good hashtags: 4+ letters, not numbers, not generic, no plural twins.
pub fn hashtag_words(text: &str, limit: usize) -> Vec<String> {
    let mut counts: std::collections::BTreeMap<String, usize> = Default::default();
    for w in content_words(text) {
        *counts.entry(w).or_default() += 1;
    }
    let mut ranked: Vec<(String, usize)> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut picked: Vec<String> = vec![];
    for (w, _) in ranked {
        let clean = w.replace('\'', "");
        if clean.chars().count() < 4 || clean.chars().all(|c| c.is_ascii_digit()) || GENERIC.contains(&clean.as_str()) {
            continue;
        }
        if picked.iter().any(|p| clean == format!("{p}s") || *p == format!("{clean}s")) {
            continue;
        }
        picked.push(clean);
        if picked.len() == limit {
            break;
        }
    }
    picked
}

// ---------- goals and features ----------

pub fn goal_keywords(goal: &str) -> &'static [&'static str] {
    match goal {
        "viral" => &["secret", "never", "nobody", "truth", "why", "how", "mistake", "actually", "crazy", "insane"],
        "funny" => &["haha", "laugh", "funny", "joke", "hilarious", "lol", "dude", "wait", "what"],
        "insightful" => &["realize", "important", "lesson", "learned", "think", "believe", "key", "truth", "matters"],
        "emotional" => &["felt", "cried", "love", "lost", "scared", "family", "remember", "hard", "heart"],
        "educational" => &["how", "step", "first", "second", "because", "means", "example", "explain", "tip"],
        "product" => &["use", "tool", "app", "product", "buy", "price", "brand", "sponsor", "recommend"],
        _ => &[],
    }
}

struct Features {
    word_count: usize,
    words_per_second: f64,
    opens_with_question: bool,
    hook_signals: Vec<&'static str>,
    goal_signals: Vec<&'static str>,
    exclamations: usize,
    laughter: bool,
    starts_cleanly: bool,
    ends_cleanly: bool,
}

impl Features {
    // shortcut: no loudness profile (ClipForge measured audio peaks); add an ffmpeg ebur128 pass if scores feel flat.
    fn new(text: &str, last: &Segment, duration: f64, goal: &str, previous: Option<&str>) -> Self {
        let lower = text.to_lowercase();
        let ws = words(text);
        let opening = first_sentence(text, 200).to_lowercase();
        let set: std::collections::BTreeSet<&str> = ws.iter().map(String::as_str).collect();
        Features {
            word_count: ws.len(),
            words_per_second: if duration > 0.0 { ws.len() as f64 / duration } else { 0.0 },
            opens_with_question: opening.contains('?'),
            hook_signals: HOOK_PHRASES.iter().copied().filter(|p| opening.contains(p)).collect(),
            goal_signals: goal_keywords(goal).iter().copied().filter(|k| set.contains(k)).collect(),
            exclamations: text.matches('!').count(),
            laughter: ["haha", "[laugh", "(laugh", "lol"].iter().any(|l| lower.contains(l)),
            starts_cleanly: previous.map(ends_sentence).unwrap_or(true),
            ends_cleanly: ends_sentence(&last.text),
        }
    }
    /// Short-form speech lands best around 2.5 to 3.5 words a second.
    fn pacing(&self) -> f64 {
        (100.0 - (self.words_per_second - 3.0).abs() * 35.0).max(0.0).trunc()
    }
    fn hook(&self) -> f64 {
        let mut s = 40.0;
        if self.opens_with_question {
            s += 20.0;
        }
        s += (self.hook_signals.len() as f64 * 15.0).min(30.0);
        if !self.starts_cleanly {
            s -= 15.0;
        }
        s.clamp(0.0, 100.0)
    }
    fn energy(&self) -> f64 {
        let mut s = 35.0 + (self.exclamations as f64 * 8.0).min(25.0);
        if self.laughter {
            s += 20.0;
        }
        s.clamp(0.0, 100.0)
    }
    fn moment(&self, text: &str, goal: &str) -> &'static str {
        let lower = text.to_lowercase();
        let any = |list: &[&str]| list.iter().any(|w| lower.contains(w));
        if self.laughter || goal == "funny" && self.exclamations > 1 {
            "funny"
        } else if goal == "product" && !self.goal_signals.is_empty() {
            "product mention"
        } else if any(&["step", "how to", "first,", "here's how"]) {
            "tutorial"
        } else if any(&["i felt", "my mom", "my dad", "cried", "i remember", "lost"]) {
            "emotional story"
        } else if any(&["disagree", "wrong", "controversial", "unpopular", "hate"]) {
            "controversy"
        } else if self.exclamations >= 2 {
            "reaction"
        } else if !self.hook_signals.is_empty() || self.opens_with_question {
            "insight"
        } else {
            match goal {
                "insightful" => "insight",
                "educational" => "tutorial",
                "emotional" => "emotional story",
                _ => "highlight",
            }
        }
    }
    fn rationale(&self) -> String {
        let mut parts: Vec<String> = vec![];
        if self.opens_with_question {
            parts.push("opens with a question".into());
        }
        if let Some(h) = self.hook_signals.first() {
            parts.push(format!("hook phrase \"{h}\""));
        }
        if self.laughter {
            parts.push("laughter in the transcript".into());
        }
        if !self.goal_signals.is_empty() {
            parts.push(format!("matches goal keywords ({})", self.goal_signals.iter().take(3).copied().collect::<Vec<_>>().join(", ")));
        }
        parts.push(format!("{:.1} words per second", self.words_per_second));
        if !self.starts_cleanly {
            parts.push("starts mid-thought".into());
        }
        let s = parts.join(", ");
        let mut c = s.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() + "."
    }
}

// ---------- detection and selection ----------

/// Slides a window over the segments and keeps the strongest non-overlapping candidates, best first.
pub fn detect(segments: &[Segment], min: f64, max: f64, goal: &str, max_candidates: usize) -> Vec<Candidate> {
    let mut scored = vec![];
    for i in 0..segments.len() {
        let mut j = i;
        while j + 1 < segments.len() && segments[j].end - segments[i].start < min {
            j += 1;
        }
        // Extend to the next sentence end when there's room left in the range.
        while j + 1 < segments.len() && !ends_sentence(&segments[j].text) && segments[j + 1].end - segments[i].start <= max {
            j += 1;
        }
        let window = &segments[i..=j];
        let start = window[0].start;
        let end = window[window.len() - 1].end.min(start + max);
        let duration = end - start;
        if duration < min * 0.8 {
            continue;
        }
        let text = window.iter().map(|s| s.text.trim()).collect::<Vec<_>>().join(" ");
        let f = Features::new(&text, &window[window.len() - 1], duration, goal, (i > 0).then(|| segments[i - 1].text.as_str()));
        let goal_bonus = (f.goal_signals.len() as f64 * 5.0).min(20.0);
        let mut score = f.hook() * 0.35 + f.energy() * 0.25 + f.pacing() * 0.25 + goal_bonus;
        if !f.ends_cleanly {
            score -= 8.0;
        }
        if f.word_count < 15 {
            score -= 20.0;
        }
        scored.push(Candidate {
            start,
            end,
            hook: first_sentence(&text, 120),
            excerpt: truncate(&text, 600),
            moment: f.moment(&text, goal),
            score: score.clamp(0.0, 100.0) as i32,
            rationale: f.rationale(),
        });
    }
    scored.sort_by(|a, b| b.score.cmp(&a.score));
    let mut picked: Vec<Candidate> = vec![];
    for c in scored {
        if picked.len() >= max_candidates {
            break;
        }
        if !picked.iter().any(|p| p.overlap(&c) > p.duration().min(c.duration()) * 0.3) {
            picked.push(c);
        }
    }
    picked
}

fn text_in(segments: &[Segment], start: f64, end: f64) -> String {
    segments.iter().filter(|s| s.end > start && s.start < end).map(|s| s.text.trim()).collect::<Vec<_>>().join(" ")
}

/// Snaps a candidate to sentence edges (within 2s) and fits it to [min, max], or None when it cannot fit.
pub fn adjust(c: &Candidate, segments: &[Segment], min: f64, max: f64) -> Option<Candidate> {
    const SNAP: f64 = 2.0;
    let mut clip = c.clone();
    let near_start = segments.iter().min_by(|a, b| (a.start - c.start).abs().total_cmp(&(b.start - c.start).abs()))?;
    if (near_start.start - c.start).abs() <= SNAP {
        clip.start = near_start.start;
    }
    let ends: Vec<&Segment> = segments.iter().filter(|s| (s.end - c.end).abs() <= SNAP && s.end > clip.start).collect();
    let by_distance = |a: &&&Segment, b: &&&Segment| (a.end - c.end).abs().total_cmp(&(b.end - c.end).abs());
    if let Some(e) = ends.iter().filter(|s| ends_sentence(&s.text)).min_by(by_distance).or_else(|| ends.iter().min_by(by_distance)) {
        clip.end = e.end;
    }
    if clip.duration() > max {
        let fitting: Vec<&Segment> = segments.iter().filter(|s| s.end > clip.start && s.end - clip.start <= max).collect();
        clip.end = fitting.iter().rev().find(|s| ends_sentence(&s.text)).or(fitting.last()).map(|s| s.end).unwrap_or(clip.start + max);
        if clip.duration() < min {
            clip.end = clip.start + max;
        }
    }
    if clip.duration() < min {
        let current = clip.end;
        for s in segments.iter().filter(|s| s.end > current) {
            if s.end - clip.start > max {
                break;
            }
            clip.end = s.end;
            if clip.duration() >= min && ends_sentence(&s.text) {
                break;
            }
        }
    }
    let fits = (min..=max).contains(&clip.duration()) || (clip.duration() - min).abs() < 0.5;
    if !fits {
        return None;
    }
    clip.excerpt = text_in(segments, clip.start, clip.end);
    Some(clip)
}

/// Picks up to `count` clips: score at least 35, fitted to length, no big overlap or repeated idea.
/// Returns them in time order with a note explaining any shortfall.
pub fn select(candidates: &[Candidate], count: usize, segments: &[Segment], min: f64, max: f64) -> (Vec<Candidate>, Option<String>) {
    let mut sorted: Vec<&Candidate> = candidates.iter().collect();
    sorted.sort_by(|a, b| b.score.cmp(&a.score));
    let (mut chosen, mut low, mut dupes, mut length): (Vec<Candidate>, usize, usize, usize) = (vec![], 0, 0, 0);
    for c in sorted {
        if chosen.len() >= count {
            break;
        }
        if c.score < 35 {
            low += 1;
            continue;
        }
        let Some(a) = adjust(c, segments, min, max) else {
            length += 1;
            continue;
        };
        if chosen.iter().any(|x| x.overlap(&a) > 1.0 || similarity(&x.excerpt, &a.excerpt) > 0.5) {
            dupes += 1;
            continue;
        }
        chosen.push(a);
    }
    let note = (chosen.len() < count).then(|| {
        let mut reasons = vec![];
        if low > 0 {
            reasons.push(format!("{low} scored too low to be worth posting"));
        }
        if dupes > 0 {
            reasons.push(format!("{dupes} overlapped or repeated a stronger clip"));
        }
        if length > 0 {
            reasons.push(format!("{length} couldn't fit the length without cutting mid-sentence"));
        }
        let detail = if reasons.is_empty() { "The video didn't have more distinct moments.".into() } else { format!("Of the other candidates, {}.", reasons.join(", ")) };
        format!("Found {} of the {count} clips you asked for. {detail}", chosen.len())
    });
    chosen.sort_by(|a, b| a.start.total_cmp(&b.start));
    (chosen, note)
}

/// What the Clips page asks for: a link or file, the goal, how many clips and how long, and the framing.
#[derive(Deserialize, Debug)]
pub struct ClipsRequest {
    pub source: String,
    pub goal: String,
    pub count: usize,
    pub min: f64,
    pub max: f64,
    /// "fill" crops to fill 9:16; "fit" shows the whole frame over a blurred copy.
    pub framing: String,
}

pub fn validate(r: &ClipsRequest) -> Result<(), String> {
    if r.source.trim().is_empty() {
        return Err("paste a link or pick a video file".into());
    }
    if !(1..=10).contains(&r.count) {
        return Err("ask for 1 to 10 clips".into());
    }
    if !(r.min >= 5.0 && r.max <= 180.0 && r.min < r.max) {
        return Err("clip length must be between 5 and 180 seconds, shortest first".into());
    }
    if !["fill", "fit"].contains(&r.framing.as_str()) {
        return Err("pick fill or fit framing".into());
    }
    Ok(())
}

/// Title, description and hashtags built only from the clip's own words.
pub fn metadata(c: &Candidate) -> (String, String, Vec<String>) {
    let title = truncate(c.hook.trim_end_matches(['.', '!']), 90);
    let tags = hashtag_words(&c.excerpt, 4);
    let line = tags.iter().map(|t| format!("#{t}")).collect::<Vec<_>>().join(" ");
    let description = format!("{}\n\n{line} #shorts", truncate(&c.excerpt, 300));
    (title, description, tags)
}

/// Joins whisper's word-level entries into sentences: a sentence ends at . ! ?, a pause over a second, or
/// after 12 seconds. Apostrophe pieces ("'s") and punctuation attach without a space.
pub fn sentences(words: &[Segment]) -> Vec<Segment> {
    let mut out: Vec<Segment> = vec![];
    let mut cur: Option<Segment> = None;
    for w in words {
        let piece = w.text.trim();
        if piece.is_empty() {
            continue;
        }
        if let Some(c) = &cur {
            if w.start - c.end > 1.0 {
                out.push(cur.take().unwrap());
            }
        }
        match &mut cur {
            Some(c) => {
                let glue = piece.starts_with(|ch: char| ch.is_alphanumeric());
                if glue {
                    c.text.push(' ');
                }
                c.text.push_str(piece);
                c.end = w.end;
            }
            None => cur = Some(Segment { start: w.start, end: w.end, text: piece.to_string() }),
        }
        let done = cur.as_ref().is_some_and(|c| ends_sentence(&c.text) || c.end - c.start >= 12.0);
        if done {
            out.push(cur.take().unwrap());
        }
    }
    out.extend(cur);
    out
}

/// Captions from word timings: up to three words per line, breaking at sentence ends, relative to `start`.
pub fn caption_chunks(words: &[Segment], start: f64, end: f64) -> Vec<(f64, f64, String)> {
    let mut out: Vec<(f64, f64, String)> = vec![];
    let mut cur: Option<(f64, f64, String, usize)> = None;
    for w in words.iter().filter(|w| w.end > start && w.start < end) {
        let piece = w.text.trim();
        if piece.is_empty() {
            continue;
        }
        let glue = !piece.starts_with(|ch: char| ch.is_alphanumeric());
        match &mut cur {
            Some((_, e, text, n)) if glue || *n < 3 => {
                if !glue {
                    text.push(' ');
                    *n += 1;
                }
                text.push_str(piece);
                *e = w.end;
            }
            _ => {
                out.extend(cur.take().map(|(a, b, t, _)| (a, b, t)));
                cur = Some((w.start, w.end, piece.to_string(), 1));
            }
        }
        if ends_sentence(piece) {
            out.extend(cur.take().map(|(a, b, t, _)| (a, b, t)));
        }
    }
    out.extend(cur.map(|(a, b, t, _)| (a, b, t)));
    out.into_iter().map(|(a, b, t)| ((a - start).max(0.0), b.min(end) - start, t)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(start: f64, end: f64, text: &str) -> Segment {
        Segment { start, end, text: text.into() }
    }

    /// A 3-minute talk: filler, then a strong hooky stretch, then filler again.
    fn talk() -> Vec<Segment> {
        let mut v = vec![];
        let mut t = 0.0;
        for _ in 0..10 {
            v.push(seg(t, t + 6.0, "so yeah we were just kind of talking about the weekend and stuff and things"));
            t += 6.0;
        }
        for line in [
            "Here's the secret nobody tells you about editing videos?",
            "You have to cut every pause, because viewers leave in two seconds!",
            "The biggest mistake is a slow intro, and I was wrong about that for years.",
            "Stop explaining and show the result first, then the steps.",
            "That one change doubled my views in a month, which is crazy!",
        ] {
            v.push(seg(t, t + 7.0, line));
            t += 7.0;
        }
        for _ in 0..10 {
            v.push(seg(t, t + 6.0, "anyway um so then we went home and it was fine I guess and then"));
            t += 6.0;
        }
        v
    }

    #[test]
    fn text_helpers_match_clipforge() {
        assert!(ends_sentence("Done!") && !ends_sentence("and then"));
        assert_eq!(first_sentence("Hi there. Next.", 120), "Hi there.");
        assert!(similarity("editing videos pauses", "editing videos pauses") > 0.99);
        assert_eq!(similarity("", ""), 0.0);
        assert_eq!(hashtag_words("editing editing videos video 2024 something pauses", 3), ["editing", "pauses", "video"]);
    }

    #[test]
    fn finds_the_hooky_stretch_and_explains_it() {
        let segs = talk();
        let found = detect(&segs, 20.0, 45.0, "viral", 10);
        let best = &found[0];
        assert!(best.start >= 59.0 && best.start <= 70.0, "best clip should start in the hook section, got {}", best.start);
        assert!(best.score > found.last().unwrap().score);
        assert!(best.rationale.contains("words per second") && !best.hook.is_empty());
        assert!(detect(&[], 20.0, 45.0, "viral", 5).is_empty());
    }

    #[test]
    fn selects_fitted_distinct_clips_in_time_order() {
        let segs = talk();
        let found = detect(&segs, 20.0, 45.0, "viral", 10);
        let (clips, note) = select(&found, 3, &segs, 20.0, 45.0);
        assert!(!clips.is_empty());
        for c in &clips {
            assert!(c.end - c.start <= 45.0 + 1e-9 && c.end - c.start >= 19.5);
        }
        assert!(clips.windows(2).all(|w| w[0].start <= w[1].start));
        assert!(clips.windows(2).all(|w| w[0].overlap(&w[1]) <= 1.0));
        if clips.len() < 3 {
            assert!(note.unwrap().starts_with(&format!("Found {} of the 3", clips.len())));
        }
    }

    #[test]
    fn metadata_and_captions_come_from_the_clip() {
        let c = Candidate { start: 0.0, end: 10.0, hook: "Here's the secret.".into(), excerpt: "editing editing pauses pauses viewers".into(), moment: "insight", score: 80, rationale: String::new() };
        let (title, description, tags) = metadata(&c);
        assert_eq!(title, "Here's the secret");
        assert!(description.contains("#editing") && description.ends_with("#shorts") && tags.contains(&"pauses".to_string()));
        let words = [seg(10.0, 10.5, "Here"), seg(10.5, 10.6, "'s"), seg(10.6, 11.0, "the"), seg(11.0, 11.5, "secret"), seg(11.5, 11.6, "."), seg(11.8, 12.2, "You"), seg(12.2, 12.6, "cut")];
        let caps = caption_chunks(&words, 10.0, 13.0);
        assert_eq!(caps[0].2, "Here's the secret.");
        assert!((caps[0].1 - 1.6).abs() < 1e-9, "a line ends with its last word");
        assert_eq!(caps[1].2, "You cut");
        assert!((caps[1].0 - 1.8).abs() < 1e-9);
        let s = sentences(&words);
        assert_eq!(s.len(), 2);
        assert_eq!((s[0].text.as_str(), s[0].start, s[0].end), ("Here's the secret.", 10.0, 11.6));
        assert_eq!(s[1].text, "You cut");
        let gap = sentences(&[seg(0.0, 1.0, "wait"), seg(3.0, 4.0, "what")]);
        assert_eq!(gap.len(), 2, "a pause over a second splits");
    }

    #[test]
    fn validates_clip_requests() {
        let ok = ClipsRequest { source: "a.mp4".into(), goal: "viral".into(), count: 3, min: 20.0, max: 60.0, framing: "fill".into() };
        assert!(validate(&ok).is_ok());
        assert!(validate(&ClipsRequest { count: 0, ..ok }).is_err());
        let ok = ClipsRequest { source: "a.mp4".into(), goal: "viral".into(), count: 3, min: 60.0, max: 20.0, framing: "fill".into() };
        assert!(validate(&ok).is_err());
        assert!(validate(&ClipsRequest { min: 20.0, max: 60.0, framing: "zoom".into(), ..ok }).is_err());
    }
}
