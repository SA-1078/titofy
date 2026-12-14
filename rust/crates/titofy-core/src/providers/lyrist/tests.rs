use super::*;

fn resp(title: &str, artist: &str) -> LyristResponse {
    LyristResponse {
        lyrics: Some("Primera línea de la letra\nSegunda línea de la letra".to_string()),
        title: Some(title.to_string()),
        artist: Some(artist.to_string()),
        error: None,
    }
}

#[test]
fn rejects_other_song_of_same_artist() {
    let r = parse_response(resp("Otra Canción Distinta", "Queen"), "Bohemian Rhapsody", "Queen", None);
    assert!(r.is_none());
}

#[test]
fn accepts_matching_title_variant() {
    let r = parse_response(resp("Bohemian Rhapsody (Remastered)", "Queen"), "Bohemian Rhapsody", "Queen", None);
    let data = r.expect("debe aceptar la misma canción");
    assert_eq!(data.lines.len(), 2);
}

#[test]
fn accepts_when_response_has_no_title() {
    let mut d = resp("x", "Queen");
    d.title = None;
    assert!(parse_response(d, "Bohemian Rhapsody", "Queen", None).is_some());
}
