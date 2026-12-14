use std::ffi::CStr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use serde_json::Value;

use super::common::resolve_lrc_output_path;
use super::*;

#[test]
fn lrc_output_path_never_contains_colon_and_is_unique_per_audio() {
    let dirs = vec![PathBuf::from("cache")];
    let yt = resolve_lrc_output_path("youtube:abc", None, &dirs);
    assert!(!yt.file_name().unwrap().to_string_lossy().contains(':'));
    let a = resolve_lrc_output_path("/m/a/01.mp3", None, &dirs);
    let b = resolve_lrc_output_path("/m/b/01.mp3", None, &dirs);
    assert_ne!(a, b);
}

#[test]
fn health_and_models_ffi_roundtrip() {
    let ptr = titofy_health();
    assert!(!ptr.is_null());
    let json_str = unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() };
    titofy_free_string(ptr);
    let parsed: Value = serde_json::from_str(&json_str).expect("valid json");
    assert_eq!(parsed["ok"], true);
    assert_eq!(parsed["data"]["engine"], "rust_native");

    let m_ptr = titofy_list_models();
    let m_str = unsafe { CStr::from_ptr(m_ptr).to_string_lossy().into_owned() };
    titofy_free_string(m_ptr);
    let m_val: Value = serde_json::from_str(&m_str).expect("valid models json");
    assert_eq!(m_val["data"]["models"].as_array().unwrap().len(), 3);
}

#[test]
fn only_one_thread_wins_the_download_race() {
    let rt = crate::runtime::EngineRuntime::global();
    let model = "race-test-model";
    let winners = Arc::new(AtomicUsize::new(0));
    let handles: Vec<_> = (0..16)
        .map(|_| {
            let w = Arc::clone(&winners);
            std::thread::spawn(move || {
                if crate::models::try_begin_download(crate::runtime::EngineRuntime::global(), model).is_ok() {
                    w.fetch_add(1, Ordering::SeqCst);
                }
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    assert_eq!(winners.load(Ordering::SeqCst), 1);
    rt.model_downloads.lock().unwrap().remove(model);
}

#[test]
fn user_cache_dir_follows_each_platform() {
    use crate::cache_dirs::user_lrc_dir_with;
    let env = |k: &str| match k {
        "LOCALAPPDATA" => Some("C:/Users/u/AppData/Local".to_string()),
        "HOME" => Some("/home/u".to_string()),
        _ => None,
    };
    let win = user_lrc_dir_with("windows", env).unwrap();
    assert!(win.to_string_lossy().replace('\\', "/").ends_with("Titofy/lrc"));
    let mac = user_lrc_dir_with("macos", env).unwrap();
    assert!(mac.to_string_lossy().contains("Application Support"));
    let linux = user_lrc_dir_with("linux", env).unwrap();
    assert!(linux.to_string_lossy().replace('\\', "/").ends_with(".local/share/titofy/lrc"));
    assert!(user_lrc_dir_with("windows", |_| None).is_none());
}

#[test]
fn unwritable_dir_is_detected_and_default_cache_is_never_empty() {
    use crate::cache_dirs::{default_cache_dirs, is_writable_dir};
    let file = std::env::temp_dir().join(format!("titofy_notadir_{}", std::process::id()));
    std::fs::write(&file, b"x").unwrap();
    // Un archivo no puede ser un directorio de caché.
    assert!(!is_writable_dir(&file.join("lrc")));
    let _ = std::fs::remove_file(&file);
    assert!(!default_cache_dirs().is_empty());
}

#[test]
fn init_rejects_invalid_cache_dirs_json() {
    let bad = std::ffi::CString::new("esto no es json").unwrap();
    let ptr = titofy_init(bad.as_ptr());
    let s = unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() };
    titofy_free_string(ptr);
    let v: Value = serde_json::from_str(&s).unwrap();
    assert_eq!(v["ok"], false);
    assert!(v["error"].as_str().unwrap().contains("cache_dirs_json"));
}

#[test]
fn start_transcribe_and_align_reject_missing_audio() {
    for (f, body) in [
        (titofy_start_transcribe as extern "C" fn(*const std::ffi::c_char) -> *mut std::ffi::c_char,
         r#"{"audio_path":"Z:/no/existe/x.mp3"}"#),
        (titofy_start_align, r#"{"audio_path":"Z:/no/existe/x.mp3","lyrics_text":"hola"}"#),
    ] {
        let req = std::ffi::CString::new(body).unwrap();
        let ptr = f(req.as_ptr());
        let s = unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() };
        titofy_free_string(ptr);
        let v: Value = serde_json::from_str(&s).unwrap();
        assert_eq!(v["ok"], false, "{s}");
        assert!(v["error"].as_str().unwrap().contains("Audio no encontrado"));
    }
}

#[test]
fn prune_finished_keeps_active_tasks_and_newest_finished() {
    use crate::runtime::prune_finished;
    let mut map: std::collections::HashMap<String, &str> = std::collections::HashMap::new();
    map.insert("tr-000001".into(), "running");
    for n in 2..=10 {
        map.insert(format!("al-{n:06}"), "done");
    }
    prune_finished(&mut map, 2, |s| *s == "running");
    assert_eq!(map.len(), 3);
    assert!(map.contains_key("tr-000001"));
    assert!(map.contains_key("al-000010") && map.contains_key("al-000009"));
}
