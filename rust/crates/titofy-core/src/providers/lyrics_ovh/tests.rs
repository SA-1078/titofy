use super::*;

#[test]
fn strips_paroles_header_line() {
    let raw = "Paroles de la chanson Hello par Adele\r\nHello, it's me\nI was wondering";
    assert_eq!(strip_ovh_header(raw), "Hello, it's me\nI was wondering");
}

#[test]
fn keeps_regular_lyrics_untouched() {
    let raw = "Hello, it's me\nParoles de la chanson aparte";
    assert_eq!(strip_ovh_header(raw), raw);
    assert_eq!(strip_ovh_header("  solo una línea  "), "solo una línea");
}
