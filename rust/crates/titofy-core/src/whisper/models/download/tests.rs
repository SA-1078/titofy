use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::thread;

use sha2::{Digest, Sha256};
use whisper_rs::DtwModelPreset;

use super::*;

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("titofy_dl_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn payload() -> Vec<u8> {
    (0..50_000u32).map(|i| (i % 251) as u8).collect()
}

fn spec_for(data: &[u8], name: &'static str) -> ModelSpec {
    let sha: &'static str = Box::leak(format!("{:x}", Sha256::digest(data)).into_boxed_str());
    ModelSpec {
        id: "test",
        display_name: "test",
        filename: name,
        size_label: "test",
        description: "test",
        size_bytes: data.len() as u64,
        sha256: sha,
        dtw_preset: DtwModelPreset::Base,
    }
}

fn fast() -> Tuning {
    Tuning { idle: Duration::from_millis(800), retries: 2, backoff: Duration::from_millis(10) }
}

/// Servidor mínimo: la primera conexión corta a mitad del cuerpo; las siguientes sirven
/// el archivo (con `Range` si se pide). Devuelve la URL y las cabeceras `Range` recibidas.
fn spawn_server(data: Arc<Vec<u8>>, cut_first: bool) -> (String, Arc<std::sync::Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/f.bin", listener.local_addr().unwrap());
    let ranges = Arc::new(std::sync::Mutex::new(Vec::new()));
    let ranges_t = Arc::clone(&ranges);
    thread::spawn(move || {
        for (n, stream) in listener.incoming().enumerate() {
            let Ok(mut s) = stream else { break };
            let mut buf = [0u8; 4096];
            let len = s.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..len]).to_string();
            let start = req
                .lines()
                .find_map(|l| l.to_lowercase().strip_prefix("range: bytes=").map(str::to_string))
                .map(|v| v.trim_end_matches('-').parse::<usize>().unwrap_or(0));
            if let Some(st) = start {
                ranges_t.lock().unwrap().push(format!("bytes={st}-"));
            }
            let from = start.unwrap_or(0);
            let body = &data[from..];
            let head = if start.is_some() {
                format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {from}-{}/{}\r\nConnection: close\r\n\r\n",
                    body.len(),
                    data.len() - 1,
                    data.len()
                )
            } else {
                format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len())
            };
            let _ = s.write_all(head.as_bytes());
            if cut_first && n == 0 {
                let _ = s.write_all(&body[..body.len() / 2]);
                let _ = s.flush();
                continue; // cierra con el cuerpo incompleto
            }
            let _ = s.write_all(body);
        }
    });
    (url, ranges)
}

#[tokio::test]
async fn resumes_after_cut_and_verifies_hash_of_whole_file() {
    let data = Arc::new(payload());
    let spec = spec_for(&data, "ggml-resume.bin");
    let (url, ranges) = spawn_server(Arc::clone(&data), true);
    let dir = temp_dir("resume");
    let (path, sha) = download_spec(&Client::new(), &url, &dir, &spec, fast(), |_| {})
        .await
        .expect("debe reanudar y completar");
    assert_eq!(fs::read(&path).unwrap(), *data);
    assert_eq!(sha, spec.sha256);
    assert_eq!(ranges.lock().unwrap().len(), 1, "el segundo intento usa Range");
    assert!(!dir.join("ggml-resume.bin.part").exists());
    assert!(!dir.join("ggml-resume.bin.lock").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn resumes_from_existing_valid_part_on_disk() {
    let data = Arc::new(payload());
    let spec = spec_for(&data, "ggml-part.bin");
    let (url, ranges) = spawn_server(Arc::clone(&data), false);
    let dir = temp_dir("part");
    fs::write(dir.join("ggml-part.bin.part"), &data[..20_000]).unwrap();
    let mut first = None;
    let (path, _) = download_spec(&Client::new(), &url, &dir, &spec, fast(), |p| {
        first.get_or_insert(p.downloaded_bytes);
    })
    .await
    .unwrap();
    assert_eq!(first, Some(20_000));
    assert_eq!(ranges.lock().unwrap().as_slice(), ["bytes=20000-"]);
    assert_eq!(fs::read(path).unwrap(), *data);
    let _ = fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn corrupt_part_is_rejected_and_removed() {
    let data = Arc::new(payload());
    let spec = spec_for(&data, "ggml-bad.bin");
    let (url, _) = spawn_server(Arc::clone(&data), false);
    let dir = temp_dir("bad");
    // Prefijo del tamaño correcto pero con contenido distinto: el hash final no coincide.
    fs::write(dir.join("ggml-bad.bin.part"), vec![7u8; 20_000]).unwrap();
    let res = download_spec(&Client::new(), &url, &dir, &spec, fast(), |_| {}).await;
    assert!(res.is_err());
    assert!(!dir.join("ggml-bad.bin").exists());
    assert!(!dir.join("ggml-bad.bin.part").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn concurrent_download_of_same_file_is_refused() {
    let data = Arc::new(payload());
    let spec = spec_for(&data, "ggml-dup.bin");
    let dir = temp_dir("dup");
    let _guard = DownloadGuard::acquire(&dir.join("ggml-dup.bin")).unwrap();
    let res = download_spec(&Client::new(), "http://127.0.0.1:9/x", &dir, &spec, fast(), |_| {}).await;
    assert!(res.unwrap_err().to_string().contains("en curso"));
    let _ = fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn idle_timeout_aborts_stalled_connection() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/f.bin", listener.local_addr().unwrap());
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut s) = stream else { break };
            let mut buf = [0u8; 1024];
            let _ = s.read(&mut buf);
            let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 50000\r\n\r\nabc");
            thread::sleep(Duration::from_secs(3)); // se queda mudo
        }
    });
    let data = payload();
    let spec = spec_for(&data, "ggml-stall.bin");
    let dir = temp_dir("stall");
    let t = Tuning { idle: Duration::from_millis(300), retries: 0, backoff: Duration::from_millis(1) };
    let started = Instant::now();
    let res = download_spec(&Client::new(), &url, &dir, &spec, t, |_| {}).await;
    assert!(res.is_err());
    assert!(started.elapsed() < Duration::from_secs(2));
    let _ = fs::remove_dir_all(&dir);
}
