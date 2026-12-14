use super::*;

#[test]
fn extracts_and_cleans_genius_html_containers() {
    let html = r#"<div data-lyrics-container="true">[Coro]<br/>Cásate conmigo &amp; sé feliz<br>Por siempre</div>"#;
    let raw = extract_lyrics_from_html(html).unwrap();
    let lines = clean_genius_lines(&raw);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].text, "Cásate conmigo & sé feliz");
    assert_eq!(lines[1].text, "Por siempre");
}

#[test]
fn nested_divs_do_not_truncate_lyrics() {
    let html = r#"<div data-lyrics-container="true" class="Lyrics__Container">Línea uno<br/><div data-exclude-from-selection="true"><div>Anuncio</div></div>Línea dos<br/>Línea tres</div><div>pie</div>"#;
    let raw = extract_lyrics_from_html(html).unwrap();
    assert!(raw.contains("Línea dos"), "{raw}");
    assert!(raw.contains("Línea tres"), "{raw}");
    assert!(!raw.contains("pie"), "{raw}");
}

#[test]
fn multiple_containers_are_joined_and_legacy_div_works() {
    let html = r#"<div data-lyrics-container="true">A<br>B</div><div x>otro</div><div data-lyrics-container="true">C</div>"#;
    assert_eq!(extract_lyrics_from_html(html).unwrap(), "A\nB\nC");
    let legacy = r#"<div class="lyrics">Uno<div>Dos</div>Tres</div>"#;
    let raw = extract_lyrics_from_html(legacy).unwrap();
    assert!(raw.contains("Dos") && raw.contains("Tres"), "{raw}");
}

#[test]
fn unbalanced_container_takes_rest_of_document() {
    let html = r#"<div data-lyrics-container="true">Solo<br>abierta"#;
    assert_eq!(extract_lyrics_from_html(html).unwrap(), "Solo\nabierta");
}
