use super::*;

fn seg(start: f64, text: &str) -> TranscriptSegment {
    TranscriptSegment::simple(start, start + 3.0, text)
}

#[test]
fn detects_run_of_identical_segments() {
    let segs = vec![
        seg(0.0, "Hola amor"),
        seg(3.0, "Amor, te juro que quiero estar por ti"),
        seg(6.0, "Amor, te juro que quiero estar por ti."),
        seg(9.0, "amor te juro que quiero estar por ti"),
        seg(12.0, "Otra frase distinta"),
    ];
    assert_eq!(find_loop_start(&segs, MIN_LOOP_RUN), Some(1));
}

#[test]
fn ignores_legit_double_repetition() {
    let segs = vec![
        seg(0.0, "eres mi vida"),
        seg(3.0, "eres mi vida"),
        seg(6.0, "eres mi cielo"),
        seg(9.0, "eres mi vida"),
    ];
    assert_eq!(find_loop_start(&segs, MIN_LOOP_RUN), None);
}

#[test]
fn collapse_keeps_one_legit_repeat_and_drops_the_loop() {
    let segs = (0..6).map(|i| seg(i as f64 * 3.0, "te juro que quiero estar por ti")).collect();
    let out = collapse_loops(segs);
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].start, 0.0);
}

#[test]
fn empty_and_short_inputs_are_safe() {
    assert_eq!(find_loop_start(&[], MIN_LOOP_RUN), None);
    assert!(collapse_loops(Vec::new()).is_empty());
}
