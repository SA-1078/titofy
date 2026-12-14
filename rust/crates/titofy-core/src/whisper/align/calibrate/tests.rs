use super::*;

fn line(text: &str, start: f64, end: f64, words: Vec<(&str, f64, f64)>) -> LyricLine {
    LyricLine {
        text: text.to_string(),
        start: Some(start),
        end: Some(end),
        words: words
            .into_iter()
            .map(|(t, s, e)| LyricWord { text: t.to_string(), start: s, end: e })
            .collect(),
    }
}

#[test]
fn offset_shifts_lines_and_words() {
    let lines = vec![line("hola mundo", 10.0, 14.0, vec![("hola", 10.0, 11.0), ("mundo", 11.0, 12.5)])];
    let out = apply_offset(lines, 2.5, 12.5);
    // Canto a 12.5 s >= 6 s: se antepone un único (intro).
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].text, "(intro)");
    assert_eq!(out[0].end, Some(12.5));
    assert_eq!(out[1].start, Some(12.5));
    assert_eq!(out[1].end, Some(16.5));
    assert_eq!(out[1].words[0].start, 12.5);
    assert_eq!(out[1].words[1].end, 15.0);
}

#[test]
fn existing_intro_is_not_duplicated() {
    let lines = vec![
        line("(intro)", 0.0, 8.0, vec![]),
        line("primera", 8.0, 12.0, vec![]),
    ];
    let out = apply_offset(lines, 4.0, 12.0);
    assert_eq!(out.iter().filter(|l| l.text.starts_with("(intro")).count(), 1);
    assert_eq!(out[0].end, Some(12.0));
    assert_eq!(out[1].start, Some(12.0));
}

#[test]
fn negative_offset_clamps_at_zero_and_drops_stale_intro() {
    let lines = vec![
        line("(intro)", 0.0, 8.0, vec![]),
        line("primera", 8.0, 12.0, vec![("primera", 8.0, 9.0)]),
    ];
    // La voz real empieza a 2 s (< 6 s): sin (intro) y nada por debajo de 0.
    let out = apply_offset(lines, -7.0, 2.0);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].start, Some(1.0));
    assert_eq!(out[0].words[0].start, 1.0);
    let clamped = apply_offset(vec![line("x", 3.0, 4.0, vec![("x", 3.0, 4.0)])], -10.0, 1.0);
    assert_eq!(clamped[0].start, Some(0.0));
    assert_eq!(clamped[0].words[0].end, 0.0);
}

#[test]
fn first_vocal_skips_music_tags() {
    let seg = |text: &str, start: f64| TranscriptSegment::simple(start, start + 2.0, text.to_string());
    let segs = vec![seg("[Music]", 0.0), seg("(música)", 2.0), seg("Quiero decirte", 14.0)];
    assert_eq!(first_vocal_time(&segs), Some(14.0));
    assert_eq!(first_vocal_time(&segs[..2]), None);
}
