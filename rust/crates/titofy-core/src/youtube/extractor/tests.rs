use super::*;

#[test]
fn normalizes_youtube_and_ytmusic_urls() {
    let (k, id, _) = normalize_yt_url("https://music.youtube.com/playlist?list=PL12345");
    assert_eq!(k, YouTubeUrlKind::Playlist);
    assert_eq!(id, "PL12345");

    let (k2, id2, _) = normalize_yt_url("https://youtu.be/dQw4w9WgXcQ?si=abc");
    assert_eq!(k2, YouTubeUrlKind::Video);
    assert_eq!(id2, "dQw4w9WgXcQ");

    let (k3, _, _) = normalize_yt_url("https://example.com/watch?v=123");
    assert_eq!(k3, YouTubeUrlKind::Unknown);
}

#[test]
fn mix_list_with_video_prioritizes_the_video() {
    let (k, id, url) =
        normalize_yt_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=RDdQw4w9WgXcQ&start_radio=1");
    assert_eq!(k, YouTubeUrlKind::Video);
    assert_eq!(id, "dQw4w9WgXcQ");
    assert_eq!(url, "https://www.youtube.com/watch?v=dQw4w9WgXcQ");

    let (k, id, _) = normalize_yt_url("https://youtu.be/dQw4w9WgXcQ?list=RDMM");
    assert_eq!(k, YouTubeUrlKind::Video);
    assert_eq!(id, "dQw4w9WgXcQ");
}

#[test]
fn real_playlist_with_video_stays_playlist() {
    // Decisión documentada: con `list=PL...` y `v=` se importa la playlist (el usuario
    // suele copiar el enlace desde dentro de la playlist); solo los Mix `RD...` ceden.
    let (k, id, _) = normalize_yt_url("https://www.youtube.com/watch?v=abc&list=PLabc123");
    assert_eq!(k, YouTubeUrlKind::Playlist);
    assert_eq!(id, "PLabc123");
    let (k, _, _) = normalize_yt_url("https://music.youtube.com/watch?v=abc&list=RDCLAK5uy_x");
    assert_eq!(k, YouTubeUrlKind::Playlist);
}

#[test]
fn mix_list_without_video_stays_playlist() {
    let (k, id, _) = normalize_yt_url("https://www.youtube.com/playlist?list=RDEMabc");
    assert_eq!(k, YouTubeUrlKind::Playlist);
    assert_eq!(id, "RDEMabc");
}

#[test]
fn shorts_and_embed_paths_are_videos() {
    let (k, id, _) = normalize_yt_url("https://www.youtube.com/shorts/abc123");
    assert_eq!((k, id.as_str()), (YouTubeUrlKind::Video, "abc123"));
    let (k, _, _) = normalize_yt_url("https://www.youtube.com/");
    assert_eq!(k, YouTubeUrlKind::Unknown);
}

#[test]
fn live_urls_are_videos() {
    let (k, id, _) = normalize_yt_url("https://www.youtube.com/live/abc123XYZ_-?feature=share");
    assert_eq!((k, id.as_str()), (YouTubeUrlKind::Video, "abc123XYZ_-"));
}

#[test]
fn invalid_ids_are_rejected() {
    assert!(is_valid_youtube_id("dQw4w9WgXcQ"));
    assert!(!is_valid_youtube_id(""));
    assert!(!is_valid_youtube_id("abc def"));
    assert!(!is_valid_youtube_id("abc&list=x"));
    assert!(!is_valid_youtube_id(&"a".repeat(65)));
    let (k, _, _) = normalize_yt_url("https://www.youtube.com/watch?v=a%20b%26c");
    assert_eq!(k, YouTubeUrlKind::Unknown);
    let (k, id, _) = normalize_yt_url("https://www.youtube.com/watch?v=ok123&list=bad%2Flist");
    assert_eq!((k, id.as_str()), (YouTubeUrlKind::Video, "ok123"));
}
