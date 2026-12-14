use super::*;

fn temp_dir(tag: &str) -> PathBuf {
    let d = env::temp_dir().join(format!("titofy_dl_test_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn prefers_printed_path_with_accents() {
    let dir = temp_dir("accents");
    let f = dir.join("Canción – Año.m4a");
    fs::write(&f, b"x").unwrap();
    let stdout = format!("[download] 100%\n{}\n", f.display());
    assert_eq!(locate_downloaded_file(&stdout, &dir, "otro"), Some(f));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn falls_back_to_safe_name_with_known_extension() {
    let dir = temp_dir("fallback");
    let f = dir.join("Tema.opus");
    fs::write(&f, b"x").unwrap();
    assert_eq!(locate_downloaded_file("ruta corrupta que no existe", &dir, "Tema"), Some(f));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn returns_none_when_file_is_missing() {
    let dir = temp_dir("missing");
    assert_eq!(locate_downloaded_file("", &dir, "Nada"), None);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn sanitize_limits_length_and_trailing_dots() {
    let long = "a".repeat(500);
    assert_eq!(sanitize_filename(&long, "id").chars().count(), MAX_FILENAME_CHARS);
    assert_eq!(sanitize_filename("Tema final...  ", "id"), "Tema final");
    assert_eq!(sanitize_filename("a/b:c*d", "id"), "abcd");
    assert_eq!(sanitize_filename("///", "xyz"), "youtube_xyz");
    // Multibyte: se corta por caracteres, no por bytes (no debe entrar en pánico).
    assert_eq!(sanitize_filename(&"ñ".repeat(300), "id").chars().count(), MAX_FILENAME_CHARS);
}

#[test]
fn sanitize_avoids_reserved_windows_names() {
    assert_eq!(sanitize_filename("CON", "id"), "_CON");
    assert_eq!(sanitize_filename("nul", "id"), "_nul");
    assert_eq!(sanitize_filename("com1", "id"), "_com1");
    assert_eq!(sanitize_filename("Console", "id"), "Console");
    assert_eq!(sanitize_filename("COM0", "id"), "COM0");
}

#[test]
fn missing_download_folder_is_created_not_ignored() {
    let base = temp_dir("mkdir");
    let nested = base.join("no").join("existe");
    let got = resolve_download_folder(Some(&nested)).unwrap();
    assert_eq!(got, nested);
    assert!(nested.is_dir());
    let _ = fs::remove_dir_all(&base);
}
