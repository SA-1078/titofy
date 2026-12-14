use super::*;

fn seg(text: &str, start: f64, end: f64) -> TranscriptSegment {
    TranscriptSegment::simple(start, end, text.to_string())
}

#[test]
fn vocal_words_skip_music_and_split_wordless_segments() {
    let segs = vec![seg("[Music]", 0.0, 5.0), seg("hola amor mio", 6.0, 9.0)];
    let words = collect_vocal_words(&segs);
    assert_eq!(words.len(), 3);
    assert_eq!(words[0].word, "hola");
    assert!((words[1].start - 7.0).abs() < 1e-9);
}

#[test]
fn alignment_lrc_is_built_from_existing_segments() {
    // Misma entrada que usa la calibración: no requiere volver a inferir.
    let segs = vec![seg("quiero decirte que te amo", 12.0, 16.0)];
    let lrc = build_alignment_lrc(&segs, "Quiero decirte que te amo", "t", "small", "es");
    assert!(lrc.contains("[by:Titofy — Forced Alignment (small) | lang:es]"));
    assert!(lrc.contains("(intro)"));
    assert!(lrc.contains("]Quiero decirte que te amo"));
}

#[test]
fn language_prefers_data_language_then_es_for_auto() {
    let mut data = LyricData::from_lrc_string(
        "[00:01.00]x", "", "", None, LyricSource::OnlineSynced, None, None, None,
    );
    assert_eq!(effective_language(&data, "auto"), "es");
    assert_eq!(effective_language(&data, "en"), "en");
    data.language = Some("pt".into());
    assert_eq!(effective_language(&data, "en"), "pt");
}
