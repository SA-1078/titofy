use super::*;

#[test]
fn filters_known_hallucinations() {
    assert!(is_hallucination("Gracias por ver"));
    assert!(is_hallucination("Subtítulos por Amara.org"));
    assert!(is_hallucination("la la la la la"));
    assert!(is_hallucination("♪ ♫ ♪"));
    assert!(!is_hallucination("Quiero decirte que te amo"));
}

#[test]
fn detects_short_lines() {
    assert!(is_too_short("♪ a", 2));
    assert!(!is_too_short("Hola", 2));
}

#[test]
fn repeated_prefix_matches_python_regex() {
    // Se mantienen como alucinación: repeticiones literales de una unidad.
    assert!(is_hallucination("lalalala"));
    assert!(is_hallucination("LaLaLaLa canta"));
    assert!(is_hallucination("la la la la la"));
    assert!(is_hallucination("hey hey hey hey hey"));
    // Letra legítima con puntuación o menos repeticiones: no se descarta.
    assert!(!is_hallucination("No, no, no, no, no te vayas"));
    assert!(!is_hallucination("No no no te vayas"));
    assert!(!is_hallucination("la la la"));
    assert!(!is_hallucination("Ay ay ay, qué dolor"));
}

#[test]
fn filters_hallucinations_with_trailing_punctuation() {
    assert!(is_hallucination("Gracias por ver."));
    assert!(is_hallucination("¡Gracias por ver!"));
    assert!(is_hallucination("Thanks for watching."));
    assert!(is_hallucination("Thank you for watching!"));
    assert!(!is_hallucination("Gracias por ver mi dolor"));
}
