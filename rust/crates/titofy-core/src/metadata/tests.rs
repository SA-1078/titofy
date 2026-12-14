use super::*;

#[test]
fn missing_file_returns_error_gracefully() {
    let res = read_audio_metadata("/nonexistent/song.mp3", false);
    assert!(res.is_err());
    assert_eq!(identify_local_tags("/nonexistent/song.mp3"), (None, None, None));
}

fn pic(kind: PictureType, byte: u8) -> Picture {
    Picture::new_unchecked(kind, None, None, vec![byte])
}

#[test]
fn pick_cover_prefers_front_cover() {
    let pics = vec![pic(PictureType::Artist, 1), pic(PictureType::CoverFront, 2)];
    assert_eq!(pick_cover(&pics).unwrap().data(), &[2]);
    let only_other = vec![pic(PictureType::Artist, 1), pic(PictureType::Media, 3)];
    assert_eq!(pick_cover(&only_other).unwrap().data(), &[1]);
    assert!(pick_cover(&[]).is_none());
}
