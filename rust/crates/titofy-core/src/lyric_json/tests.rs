use std::collections::HashMap;

use serde_json::json;

use super::*;
use crate::models::{LyricLine, LyricSource, LyricWord};

fn sample() -> LyricData {
    let mut metadata = HashMap::new();
    metadata.insert("offset".to_string(), json!(1.5));
    LyricData {
        title: "T".into(),
        artist: "A".into(),
        duration: Some(200),
        language: Some("es".into()),
        source: LyricSource::OnlineAligned,
        lines: vec![LyricLine {
            text: "hola mundo".into(),
            start: Some(1.23456),
            end: Some(2.98765),
            words: vec![LyricWord { text: "hola".into(), start: 1.23456, end: 1.9999 }],
        }],
        plain_lyrics: None,
        album: None,
        provider: Some("lrclib".into()),
        metadata,
    }
}

#[test]
fn includes_words_metadata_and_rounds_to_milliseconds() {
    let v = lyric_data_to_json(&sample());
    let line = &v["lines"][0];
    assert_eq!(line["start"], json!(1.235));
    assert_eq!(line["time"], json!(1.235));
    assert_eq!(line["end"], json!(2.988));
    assert_eq!(line["words"][0]["text"], "hola");
    assert_eq!(line["words"][0]["end"], json!(2.0));
    assert_eq!(v["metadata"]["offset"], json!(1.5));
    assert_eq!(v["source"], "online_aligned");
    assert_eq!(v["plain_lyrics"], "hola mundo");
}

#[test]
fn line_without_timestamp_uses_zero_time() {
    let mut d = sample();
    d.lines[0].start = None;
    d.lines[0].end = None;
    let v = lyric_data_to_json(&d);
    assert!(v["lines"][0]["start"].is_null());
    assert_eq!(v["lines"][0]["time"], json!(0.0));
}
