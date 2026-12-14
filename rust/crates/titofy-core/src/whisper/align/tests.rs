use super::tokens::is_vocal_text;
use super::*;
use crate::postprocess::TranscriptWord;

fn mk_words(items: &[(&str, f64)]) -> Vec<TranscriptWord> {
    items
        .iter()
        .map(|(w, t)| TranscriptWord {
            word: (*w).to_string(),
            start: *t,
            end: *t + 0.4,
            probability: 0.95,
        })
        .collect()
}

#[test]
fn non_vocal_text_is_not_a_first_voice() {
    assert!(!is_vocal_text("(música)"));
    assert!(!is_vocal_text("[Music]"));
    assert!(!is_vocal_text("♪"));
    assert!(!is_vocal_text("ab"));
    assert!(is_vocal_text("Quiero decirte que te amo"));
    assert!(is_vocal_text("La música es mi vida"));
}

#[test]
fn empty_or_short_words_do_not_create_false_anchors() {
    // Todos los tokens de la línea miden >= 4 letras: antes, `contains("")`
    // hacía que las palabras vacías (`♪`) puntuaran 1.0 y anclaran en 5.0 s.
    let lines = vec!["Siempre estaré contigo mañana".to_string()];
    let words = mk_words(&[("♪", 5.0), ("♪", 6.0), ("♪", 7.0), ("♪", 8.0)]);
    let lrc = map_words_to_original_lines(&lines, &words);
    assert!(
        lrc.iter().all(|l| !l.starts_with("[00:05.")),
        "ancla falsa en el ruido: {lrc:?}"
    );
}

#[test]
fn noise_word_is_not_the_first_detected_vocal() {
    // Sin anclas, las líneas arrancan en la primera palabra real (3.0 s),
    // no en el `♪` de 1.0 s.
    let lines = vec!["zzzz yyyy".to_string()];
    let words = mk_words(&[("♪", 1.0), ("hola", 3.0)]);
    let lrc = map_words_to_original_lines(&lines, &words);
    assert!(lrc.iter().any(|l| l.starts_with("[00:03.")), "{lrc:?}");
    assert!(lrc.iter().all(|l| !l.starts_with("[00:01.")), "{lrc:?}");
}

#[test]
fn maps_words_and_inserts_intro_for_late_vocals() {
    let lines = vec![
        "Quiero decirte que te amo".to_string(),
        "Desde la primera vez".to_string(),
        "Siempre estaré contigo".to_string(),
    ];
    let words = mk_words(&[
        ("quiero", 12.0),
        ("decirte", 12.5),
        ("que", 13.0),
        ("te", 13.2),
        ("amo", 13.5),
        ("siempre", 19.0),
        ("estare", 19.5),
        ("contigo", 20.0),
    ]);

    let lrc = map_words_to_original_lines(&lines, &words);
    assert_eq!(lrc[0], "[00:00.00](intro)");
    assert_eq!(lrc[1], "[00:12.00]Quiero decirte que te amo");
    assert!(lrc[2].starts_with("[00:15.") || lrc[2].starts_with("[00:16."));
    assert_eq!(lrc[3], "[00:19.00]Siempre estaré contigo");
}

#[test]
fn lines_before_first_anchor_do_not_push_it_forward() {
    // Las dos primeras líneas no aparecen en el audio; la tercera ancla en 1.0 s.
    let lines = vec![
        "Primera frase inventada".to_string(),
        "Segunda frase inventada".to_string(),
        "Siempre estaré contigo mañana".to_string(),
    ];
    let words = mk_words(&[
        ("siempre", 1.0),
        ("estaré", 1.4),
        ("contigo", 1.8),
        ("mañana", 2.2),
    ]);
    let lrc = map_words_to_original_lines(&lines, &words);
    let anchor = lrc
        .iter()
        .find(|l| l.contains("Siempre estaré"))
        .expect("línea anclada");
    assert!(anchor.starts_with("[00:01.00]"), "ancla desplazada: {lrc:?}");
}

#[test]
fn lines_after_last_anchor_stay_inside_recognized_span() {
    let lines: Vec<String> = std::iter::once("Siempre estaré contigo mañana".to_string())
        .chain((0..10).map(|i| format!("Verso fantasma número {i}")))
        .collect();
    let words = mk_words(&[
        ("siempre", 1.0),
        ("estaré", 1.4),
        ("contigo", 1.8),
        ("mañana", 2.2),
    ]);
    let lrc = map_words_to_original_lines(&lines, &words);
    // Sin tope serían 10 * 2.5 = 25 s más allá del ancla: ahora se comprimen a +0.8 s/línea.
    let last = lrc.last().expect("hay líneas");
    let secs: f64 = last[1..3].parse::<f64>().unwrap() * 60.0 + last[4..9].parse::<f64>().unwrap();
    assert!(secs < 15.0, "cola sin límite: {lrc:?}");
}
