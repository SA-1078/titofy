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
