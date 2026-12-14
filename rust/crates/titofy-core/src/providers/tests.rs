use super::*;

#[test]
fn same_file_name_in_different_folders_gets_different_cache_names() {
    let a = lrc_cache_file_name(Path::new("/music/a/01 - Intro.mp3"));
    let b = lrc_cache_file_name(Path::new("C:\\Music\\b\\01 - Intro.mp3"));
    assert_ne!(a, b);
    // Valores de referencia compartidos con la prueba equivalente en Dart.
    assert_eq!(a, "01 - Intro-43f780a4.lrc");
    // La ruta estilo Windows solo se separa en carpetas en Windows: se
    // comprueba el hash, que es lo que debe coincidir con Dart.
    assert!(b.ends_with("-7b181690.lrc"), "{b}");
}

#[test]
fn invalid_windows_characters_are_replaced() {
    let n = lrc_cache_file_name(Path::new("youtube:abc123"));
    assert!(n.starts_with("youtube_abc123-"), "{n}");
    assert!(n.ends_with(".lrc"));
    assert!(!n.contains(':'));
}

use crate::models::LyricLine;

fn sample_lyrics() -> LyricData {
    LyricData {
        title: "Tema".to_string(),
        artist: "Artista".to_string(),
        duration: None,
        language: None,
        source: crate::models::LyricSource::OnlineSynced,
        lines: vec![LyricLine {
            text: "hola".to_string(),
            start: Some(1.0),
            end: None,
            words: Vec::new(),
        }],
        plain_lyrics: None,
        album: None,
        provider: None,
        metadata: Default::default(),
    }
}

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("titofy_prov_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn user_lrc_next_to_audio_is_never_deleted() {
    let dir = temp_dir("user_lrc");
    let audio = dir.join("tema.mp3");
    fs::write(&audio, b"x").unwrap();
    let user_lrc = dir.join("tema.lrc");
    fs::write(&user_lrc, "[00:01.00]mi letra propia").unwrap();
    let cache = dir.join("cache");

    save_lrc_if_requested(&sample_lyrics(), &[cache.as_path()], None, Some(&audio), false);

    assert_eq!(fs::read_to_string(&user_lrc).unwrap(), "[00:01.00]mi letra propia");
    assert!(cache.join(lrc_cache_file_name(&audio)).exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn identical_residual_lrc_is_removed() {
    let dir = temp_dir("residual");
    let audio = dir.join("tema.mp3");
    fs::write(&audio, b"x").unwrap();
    let data = sample_lyrics();
    let residual = dir.join("tema.lrc");
    fs::write(&residual, data.to_lrc()).unwrap();
    let cache = dir.join("cache");

    save_lrc_if_requested(&data, &[cache.as_path()], None, Some(&audio), false);

    assert!(!residual.exists(), "el residual propio debe retirarse");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn explicit_output_next_to_audio_is_not_deleted_or_clobbered() {
    let dir = temp_dir("explicit");
    let audio = dir.join("tema.mp3");
    fs::write(&audio, b"x").unwrap();
    let data = sample_lyrics();
    let out = dir.join("tema.lrc");
    fs::write(&out, data.to_lrc()).unwrap();

    save_lrc_if_requested(&data, &[], Some(&out), Some(&audio), false);

    assert!(out.exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn same_path_compares_canonically() {
    let dir = temp_dir("canon");
    let sub = dir.join("a");
    fs::create_dir_all(&sub).unwrap();
    let indirect = sub.join("..").join("a");
    assert!(same_path(&sub, &indirect));
    assert!(!same_path(&sub, &dir));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn http_client_builds_with_and_without_proxy() {
    assert!(try_build_http_client(5, false).is_ok());
    assert!(try_build_http_client(5, true).is_ok());
    let _ = build_http_client(5);
}
