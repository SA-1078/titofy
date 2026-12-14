use super::*;

fn starts(p: &ParsedLrc) -> Vec<f64> {
    p.entries.iter().filter_map(|e| e.start).collect()
}

#[test]
fn multiple_time_tags_expand_and_sort() {
    let p = parse_lrc_text("[00:30.00][00:12.50]Coro\n[00:20.00]Verso");
    assert_eq!(starts(&p), vec![12.5, 20.0, 30.0]);
    assert_eq!(p.entries[0].text, "Coro");
    assert_eq!(p.entries[1].text, "Verso");
    assert_eq!(p.entries[2].text, "Coro");
}

#[test]
fn colon_fraction_and_three_digit_minutes() {
    let p = parse_lrc_text("[01:05:50]a\n[100:00.00]b\n[00:01.5]c\n[00:02.123]d");
    let s = starts(&p);
    assert!((s[0] - 1.5).abs() < 1e-9);
    assert!((s[1] - 2.123).abs() < 1e-9);
    assert!((s[2] - 65.5).abs() < 1e-9);
    assert!((s[3] - 6000.0).abs() < 1e-9);
}

#[test]
fn offset_tag_shifts_all_lines_and_clamps() {
    // Offset positivo (estándar LRC): la letra aparece antes.
    let p = parse_lrc_text("[offset:+500]\n[00:10.00]a\n[00:00.20]b");
    let s = starts(&p);
    assert!((s[0] - 0.0).abs() < 1e-9);
    assert!((s[1] - 9.5).abs() < 1e-9);
    let n = parse_lrc_text("[offset:-1000]\n[00:10.00]a");
    assert!((starts(&n)[0] - 11.0).abs() < 1e-9);
}

#[test]
fn netease_credit_json_lines_are_dropped() {
    let lrc = "{\"t\":0,\"c\":[{\"tx\":\"作词: \"},{\"tx\":\"Autor\"}]}\n\
               [00:00.00]{\"t\":0,\"c\":[{\"tx\":\"x\"}]}\n\
               [00:05.00]Letra real\n{no es json}";
    let p = parse_lrc_text(lrc);
    let texts: Vec<&str> = p.entries.iter().map(|e| e.text.as_str()).collect();
    assert_eq!(texts, vec!["Letra real", "{no es json}"]);
}

#[test]
fn metadata_tags_and_untimed_lines() {
    let p = parse_lrc_text("\u{feff}[ti:Canción]\n[ar:Artista]\n[al:Álbum]\n[by:x]\nSin tiempo\n[00:01.00]Con tiempo");
    assert_eq!(p.title.as_deref(), Some("Canción"));
    assert_eq!(p.artist.as_deref(), Some("Artista"));
    assert_eq!(p.album.as_deref(), Some("Álbum"));
    assert_eq!(p.entries.len(), 2);
    assert_eq!(p.entries[0].start, None);
}

#[test]
fn invalid_tags_are_not_times() {
    assert!(split_time_tags("[ab:12]x").is_none());
    assert!(split_time_tags("[00:1234]x").is_none());
    assert!(split_time_tags("[0000:12]x").is_none());
    let (t, rest) = split_time_tags("[00:12] [00:30]  hola").unwrap();
    assert_eq!(t, vec![12.0, 30.0]);
    assert_eq!(rest, "hola");
}
