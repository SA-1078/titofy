use std::fs;
use std::time::{Duration, SystemTime};

use super::*;

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("titofy_part_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn set_old(path: &Path, secs: u64) {
    let old = SystemTime::now() - Duration::from_secs(secs);
    fs::File::options().write(true).open(path).unwrap().set_modified(old).unwrap();
}

#[test]
fn plan_resume_covers_all_cases() {
    assert_eq!(plan_resume(None, 100), ResumePlan::Fresh);
    assert_eq!(plan_resume(Some(0), 100), ResumePlan::Fresh);
    assert_eq!(plan_resume(Some(40), 100), ResumePlan::Resume(40));
    assert_eq!(plan_resume(Some(100), 100), ResumePlan::Complete);
    assert_eq!(plan_resume(Some(101), 100), ResumePlan::Fresh);
}

#[test]
fn second_guard_for_same_file_is_rejected_until_first_drops() {
    let dir = temp_dir("guard");
    let target = dir.join("ggml-x.bin");
    let first = DownloadGuard::acquire(&target).expect("primera descarga");
    assert!(DownloadGuard::acquire(&target).is_err());
    drop(first);
    let again = DownloadGuard::acquire(&target).expect("liberado tras el drop");
    drop(again);
    assert!(!dir.join("ggml-x.bin.lock").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn stale_lock_from_dead_process_is_taken_over() {
    let dir = temp_dir("stale");
    let lock = dir.join("ggml-y.bin.lock");
    fs::write(&lock, "999999").unwrap();
    set_old(&lock, 3600);
    assert!(DownloadGuard::acquire(&dir.join("ggml-y.bin")).is_ok());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fresh_foreign_lock_blocks_download() {
    let dir = temp_dir("foreign");
    fs::write(dir.join("ggml-z.bin.lock"), "1").unwrap();
    assert!(DownloadGuard::acquire(&dir.join("ggml-z.bin")).is_err());
    // El fallo no debe dejar la clave marcada como activa.
    fs::remove_file(dir.join("ggml-z.bin.lock")).unwrap();
    assert!(DownloadGuard::acquire(&dir.join("ggml-z.bin")).is_ok());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cleanup_removes_only_old_foreign_parts() {
    let dir = temp_dir("orphans");
    for name in ["ggml-old.bin.part", "ggml-keep.bin.part", "ggml-new.bin.part", "otro.txt"] {
        fs::write(dir.join(name), b"x").unwrap();
    }
    for name in ["ggml-old.bin.part", "ggml-keep.bin.part", "otro.txt"] {
        set_old(&dir.join(name), 30 * 24 * 3600);
    }
    let n = cleanup_orphan_parts(&dir, "ggml-keep.bin.part", ORPHAN_MAX_AGE);
    assert_eq!(n, 1);
    assert!(!dir.join("ggml-old.bin.part").exists());
    assert!(dir.join("ggml-keep.bin.part").exists());
    assert!(dir.join("ggml-new.bin.part").exists());
    assert!(dir.join("otro.txt").exists());
    let _ = fs::remove_dir_all(&dir);
}
