use super::*;

fn tok(s: &str, t0: i64, t1: i64) -> RawToken {
    RawToken {
        bytes: s.as_bytes().to_vec(),
        t0,
        t1,
        prob: 0.9,
    }
}

#[test]
fn joins_subtokens_into_words() {
    let toks = vec![tok(" Quie", 100, 120), tok("ro", 120, 140), tok(" amar", 150, 190)];
    let w = group_tokens_into_words(&toks, 1.0, 2.0);
    assert_eq!(w.len(), 2);
    assert_eq!(w[0].word, "Quiero");
    assert_eq!(w[1].word, "amar");
}

#[test]
fn utf8_split_across_tokens_is_reassembled() {
    // "世" = E4 B8 96 partido en dos tokens; "😀" = F0 9F 98 80 en tres.
    let world = "世".as_bytes();
    let emoji = "😀".as_bytes();
    let toks = vec![
        RawToken { bytes: [b" ".as_slice(), &world[..1]].concat(), t0: 0, t1: 10, prob: 0.8 },
        RawToken { bytes: world[1..].to_vec(), t0: 10, t1: 20, prob: 0.8 },
        RawToken { bytes: [b" ".as_slice(), &emoji[..2]].concat(), t0: 20, t1: 30, prob: 0.8 },
        RawToken { bytes: emoji[2..3].to_vec(), t0: 30, t1: 35, prob: 0.8 },
        RawToken { bytes: emoji[3..].to_vec(), t0: 35, t1: 40, prob: 0.8 },
    ];
    let w = group_tokens_into_words(&toks, 0.0, 1.0);
    assert_eq!(w.len(), 2);
    assert_eq!(w[0].word, "世");
    assert_eq!(w[1].word, "😀");
    assert!(w.iter().all(|x| !x.word.contains('\u{FFFD}')));
    assert!((w[1].end - 0.40).abs() < 1e-9);
}

#[test]
fn timestamps_are_clamped_to_segment() {
    // t0 por delante del segmento, t1 pasado de seg_end y t1 < t0.
    let toks = vec![
        tok(" antes", -1, -1),
        tok(" tarde", 300, 900),
        tok(" roto", 250, 200),
        tok(" final", 400, 410),
    ];
    let w = group_tokens_into_words(&toks, 1.0, 3.0);
    for x in &w {
        assert!(x.start >= 1.0 && x.start <= x.end && x.end <= 3.0, "{x:?}");
    }
}

#[test]
fn skips_special_tokens() {
    let toks = vec![tok("[_BEG_]", 0, 0), tok("<|es|>", 0, 0), tok(" hola", 10, 30), tok("  ", 30, 31)];
    let w = group_tokens_into_words(&toks, 0.0, 1.0);
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].word, "hola");
}
