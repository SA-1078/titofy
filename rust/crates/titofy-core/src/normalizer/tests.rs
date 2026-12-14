use super::*;

#[test]
fn cleans_youtube_and_bitrate_noise() {
    assert_eq!(
        clean_query(Some("Silvestre Dangond - Cásate Conmigo (Official Video)(MP3_160K)")),
        "Silvestre Dangond - Cásate Conmigo"
    );
    assert_eq!(
        clean_query(Some("Song Name (1080P_HD) | Official Channel")),
        "Song Name"
    );
}

#[test]
fn cleans_redundant_artist_and_descriptors() {
    let (a, t) = clean_song_metadata(Some("Winiaypa Grupo Musical"), Some("Ay Casi Casi - Winiaypa"));
    assert_eq!(a, "Winiaypa");
    assert_eq!(t, "Ay Casi Casi");
}

#[test]
fn extracts_filename_artist_title() {
    let (a, t) = extract_artist_title_from_filename("01 - Corazón Serrano - En qué brazos estará (Video lyric)(MP3_160K).mp3");
    assert_eq!(a.as_deref(), Some("Corazón Serrano"));
    assert_eq!(t, "En qué brazos estará");
}

#[test]
fn rejects_wrong_script_lyrics() {
    let latin = "Silvestre Dangond Casate Conmigo";
    let russian = "Привет мир это длинная песня на русском языке чтобы проверить фильтр алфавита";
    assert!(!is_lyrics_script_compatible(latin, russian));
    assert!(is_lyrics_script_compatible(latin, "Quiero decirte que te amo con todo mi corazón hoy"));
}

#[test]
fn validates_artist_compatibility() {
    assert!(is_artist_compatible(Some("Silvestre Dangond"), Some("Silvestre Dangond & Nicky Jam")));
    assert!(!is_artist_compatible(Some("Silvestre Dangond"), Some("Metallica")));
}


#[test]
fn feat_only_matches_whole_words() {
    for name in ["Daft Punk", "Left Behind", "Lift Me Up", "Soft Parade", "Defeat Them"] {
        assert_eq!(clean_query(Some(name)), name, "{name}");
    }
    assert_eq!(clean_query(Some("Tema (feat. Alguien)")), "Tema");
    assert_eq!(clean_query(Some("Tema ft. Alguien")), "Tema");
    assert_eq!(clean_query(Some("Tema featuring Alguien")), "Tema");
}

#[test]
fn slash_inside_names_is_kept() {
    assert_eq!(clean_query(Some("AC/DC")), "AC/DC");
    assert_eq!(clean_query(Some("Face/Off")), "Face/Off");
    assert_eq!(clean_query(Some("Canción | Canal Oficial")), "Canción");
}

#[test]
fn video_titles_are_not_treated_as_file_paths() {
    assert_eq!(parse_video_title("Mr. Brightside"), (None, "Mr. Brightside".to_string()));
    assert_eq!(parse_video_title("7 Rings"), (None, "7 Rings".to_string()));
    assert_eq!(
        parse_video_title("AC/DC - Back in Black"),
        (Some("AC/DC".to_string()), "Back in Black".to_string())
    );
    assert_eq!(
        parse_video_title("X - Tema (feat. Y)"),
        (Some("X".to_string()), "Tema".to_string())
    );
}

#[test]
fn combining_mark_table_covers_japanese_arabic_hebrew() {
    use super::clean::is_combining_mark;
    assert!(is_combining_mark('\u{3099}'));
    assert!(is_combining_mark('\u{309A}'));
    assert!(is_combining_mark('\u{064E}')); // fatha
    assert!(is_combining_mark('\u{0651}')); // shadda
    assert!(is_combining_mark('\u{05B8}')); // qamats
    assert!(is_combining_mark('\u{0301}'));
    assert!(is_combining_mark('\u{FE0F}'));
    assert!(!is_combining_mark('a'));
    assert!(!is_combining_mark('が'));
    assert!(!is_combining_mark('\u{0627}')); // alef (letra)
}

#[test]
fn normalize_keeps_japanese_words_whole() {
    // NFKD parte "が" en "か" + U+3099: la marca no debe dejar un espacio en medio.
    assert_eq!(normalize_for_match(Some("がっこう")), "かっこう");
    assert_eq!(normalize_for_match(Some("ぱぴぷ")), "はひふ");
}

#[test]
fn normalize_strips_arabic_diacritics() {
    assert_eq!(
        normalize_for_match(Some("مُحَمَّد")),
        normalize_for_match(Some("محمد"))
    );
}

#[test]
fn title_compat_accepts_variants_and_rejects_other_songs() {
    assert!(is_title_compatible("Bohemian Rhapsody", "Bohemian Rhapsody"));
    assert!(is_title_compatible("Hello", "Hello (Remastered 2011)"));
    assert!(is_title_compatible("Cásate Conmigo", "Casate conmigo"));
    assert!(!is_title_compatible("Bohemian Rhapsody", "Another One Bites the Dust"));
    assert!(!is_title_compatible("Yesterday", "Tomorrow Never Knows"));
    // Sin título candidato no hay forma de validar: se acepta.
    assert!(is_title_compatible("Cualquiera", ""));
}
