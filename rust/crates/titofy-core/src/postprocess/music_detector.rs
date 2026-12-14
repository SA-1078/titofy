// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Clasificador heurístico de secciones musicales (`intro`, `outro`, `instrumental`, `coro`, `interludio`).
//! Port de `backend/music_detector.py`.

use std::sync::OnceLock;

use regex::Regex;

use super::TranscriptSegment;

fn is_music_placeholder(text: &str) -> bool {
    static MUSIC_RE: OnceLock<Regex> = OnceLock::new();
    let re = MUSIC_RE.get_or_init(|| Regex::new(r"(?i)^\s*\(m[uú]sica\)\s*$").unwrap());
    re.is_match(text)
}

fn check_chorus_context(segments: &[TranscriptSegment], music_idx: usize) -> bool {
    let mut before_text: Option<String> = None;
    let start_back = music_idx.saturating_sub(3);
    for j in (start_back..music_idx).rev() {
        let t = segments[j].text.trim();
        if !t.is_empty() && !t.starts_with('(') {
            before_text = Some(t.to_lowercase());
            break;
        }
    }

    let mut after_text: Option<String> = None;
    let end_fwd = (music_idx + 4).min(segments.len());
    for seg in &segments[(music_idx + 1)..end_fwd] {
        let t = seg.text.trim();
        if !t.is_empty() && !t.starts_with('(') {
            after_text = Some(t.to_lowercase());
            break;
        }
    }

    let (Some(before), Some(after)) = (before_text, after_text) else {
        return false;
    };

    let b_words: Vec<&str> = before.split_whitespace().take(4).collect();
    let a_words: Vec<&str> = after.split_whitespace().take(4).collect();

    if !b_words.is_empty() && b_words == a_words {
        return true;
    }
    b_words.len() >= 3 && a_words.len() >= 3 && b_words[..3] == a_words[..3]
}

/// Convierte etiquetas genéricas `(música)` en etiquetas contextuales según posición y duración.
pub fn classify_sections(segments: &mut [TranscriptSegment], total_duration: f64) {
    if segments.is_empty() || total_duration <= 0.0 {
        return;
    }

    let snapshot: Vec<TranscriptSegment> = segments.to_vec();
    for i in 0..segments.len() {
        if !is_music_placeholder(&segments[i].text) {
            continue;
        }

        let start = segments[i].start;
        let end = segments[i].end.max(start);
        let duration = end - start;
        let pos_pct = start / total_duration;

        let label = if pos_pct < 0.10 {
            "intro"
        } else if pos_pct > 0.92 {
            "outro"
        } else if duration > 12.0 {
            "instrumental"
        } else if check_chorus_context(&snapshot, i) {
            "coro"
        } else {
            "interludio"
        };

        segments[i].text = format!("({label})");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_intro_chorus_and_outro() {
        let mut segs = vec![
            TranscriptSegment::simple(0.0, 8.0, "(música)"),
            TranscriptSegment::simple(30.0, 34.0, "cásate conmigo mi amor"),
            TranscriptSegment::simple(35.0, 40.0, "(música)"),
            TranscriptSegment::simple(41.0, 45.0, "cásate conmigo mi amor"),
            TranscriptSegment::simple(190.0, 200.0, "(música)"),
        ];
        classify_sections(&mut segs, 200.0);
        assert_eq!(segs[0].text, "(intro)");
        assert_eq!(segs[2].text, "(coro)");
        assert_eq!(segs[4].text, "(outro)");
    }
}
