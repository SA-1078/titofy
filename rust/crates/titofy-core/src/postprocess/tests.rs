use super::*;

#[test]
fn postprocess_removes_hallucinations_and_preserves_chorus() {
    let input = vec![
        TranscriptSegment::simple(0.0, 2.0, "Gracias por ver"),
        TranscriptSegment::simple(10.0, 14.0, "Te quiero mucho mi vida"),
        TranscriptSegment::simple(14.5, 18.0, "Te quiero mucho mi vida"), // duplicado inmediato
        TranscriptSegment::simple(35.0, 39.0, "Te quiero mucho mi vida"), // estribillo (>8s gap)
    ];
    let out = postprocess_segments(&input, 85);
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].start, 10.0);
    assert_eq!(out[1].start, 35.0);
}

#[test]
fn music_tag_only_when_whole_line_is_a_tag() {
    for tag in ["Music", "[Music]", "(música)", "Música.", "  [MÚSICA] ", "♪♪", "♫ - ♫"] {
        assert_eq!(normalize_music_tags(tag), "(música)", "tag: {tag}");
    }
    for lyric in [
        "La música es mi vida",
        "I love music",
        "Quiero decirte que te amo",
        "(música) Quiero decirte",
    ] {
        assert_eq!(normalize_music_tags(lyric), lyric, "lyric: {lyric}");
    }
}

#[test]
fn note_symbols_around_lyrics_keep_the_text() {
    assert_eq!(
        clean_transcribed_text("♪ Quiero decirte que te amo ♪", "es"),
        "Quiero decirte que te amo"
    );
    assert_eq!(clean_transcribed_text("♪♪", "es"), "(música)");
    assert_eq!(clean_transcribed_text("[Music]", "en"), "(música)");
    assert_eq!(
        clean_transcribed_text("La música es mi vida", "es"),
        "La música es mi vida"
    );
}

#[test]
fn cleans_intra_repetition_and_splits_long_lines() {
    let rep = clean_intra_repetition("lo que se fue, lo que se fue, lo que se fue");
    assert_eq!(rep, "lo que se fue");

    let parts = split_long_segment(
        "Cuando te miro a los ojos, siento que el mundo se detiene despacio",
        10.0,
        16.0,
        42,
    );
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0].0, 10.0);
    assert!(parts[1].0 > 10.0 && parts[1].0 < 16.0);
}

#[test]
fn fuzzy_duplicate_keeps_earliest_start_and_compares_chars() {
    // Misma línea con y sin tildes: el texto con tildes tiene MÁS bytes pero igual o menos
    // caracteres; se debe conservar el más largo en caracteres y el inicio del primero.
    let input = vec![
        TranscriptSegment::simple(10.0, 12.0, "Te quiero mucho mi vida"),
        TranscriptSegment::simple(12.5, 15.0, "Te quiero mucho mi vida ya"),
    ];
    let out = postprocess_segments(&input, 80);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].start, 10.0);
    assert_eq!(out[0].end, 15.0);
    assert!(out[0].text.ends_with("ya"));

    let accents = vec![
        TranscriptSegment::simple(10.0, 12.0, "Corazón en pié"),
        TranscriptSegment::simple(12.5, 15.0, "Corazon en pie!"),
    ];
    let out = postprocess_segments(&accents, 80);
    assert_eq!(out.len(), 1);
    // "Corazon en pie!" tiene 15 caracteres frente a 14: gana por caracteres.
    assert_eq!(out[0].text, "Corazon en pie!");
    assert_eq!(out[0].start, 10.0);
}
