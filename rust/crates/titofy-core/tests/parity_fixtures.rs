// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Tests de paridad contra casos reales de `backend/lrc/`.

use std::fs;
use std::path::PathBuf;

use titofy_core::models::{LyricData, LyricSource};
use titofy_core::normalizer::{
    clean_query, extract_artist_title_from_filename, generate_search_variations, split_artists,
};
use titofy_core::postprocess::parse_lrc_file;

#[test]
fn parses_all_bundled_lrc_fixtures() {
    let lrc_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    assert!(lrc_dir.exists(), "falta carpeta de fixtures: {}", lrc_dir.display());

    let mut checked = 0usize;
    for entry in fs::read_dir(&lrc_dir).expect("leer tests/fixtures") {
        let path = entry.expect("entrada").path();
        if path.extension().and_then(|e| e.to_str()) != Some("lrc") {
            continue;
        }
        let raw = fs::read_to_string(&path).expect("leer contenido lrc");
        let parsed = LyricData::from_lrc_string(
            &raw,
            "",
            "",
            None,
            LyricSource::Cache,
            None,
            None,
            None,
        );
        assert!(!parsed.lines.is_empty(), "LRC no parseado: {}", path.display());
        let segs = parse_lrc_file(&path).expect("parse_lrc_file");
        assert!(!segs.is_empty(), "sin segmentos en {}", path.display());
        checked += 1;
    }
    assert!(checked >= 3, "se esperaban al menos 3 fixtures .lrc");
}

#[test]
fn normalizes_real_multi_artist_tracks() {
    let (artist, title) = extract_artist_title_from_filename(
        "Silvestre Dangond_ Nicky Jam - Cásate Conmigo (Official Video)(MP3_160K).mp3",
    );
    assert_eq!(title, "Cásate Conmigo");
    let raw_artist = artist.expect("artista extraído");
    let parts = split_artists(Some(&raw_artist));
    assert!(!parts.is_empty());

    let variations = generate_search_variations(Some("Silvestre Dangond, Nicky Jam"), "Cásate Conmigo");
    assert!(variations.iter().any(|v| v.artist == "Silvestre Dangond" && v.title == "Cásate Conmigo"));
    assert!(variations.iter().any(|v| v.artist == "Nicky Jam" && v.title == "Cásate Conmigo"));

    assert_eq!(
        clean_query(Some("Silvestre Dangond_ NATTI NATASHA - Justicia (Official Video)(1080P_HD)")),
        "Silvestre Dangond_ NATTI NATASHA - Justicia"
    );
}
