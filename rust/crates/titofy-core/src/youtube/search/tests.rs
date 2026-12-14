use super::*;
use serde_json::json;

#[test]
fn target_collapses_spaces_and_clamps_limit() {
    assert_eq!(build_search_target("  daft   punk  ", 5).as_deref(), Some("ytsearch5:daft punk"));
    assert_eq!(build_search_target("x", 0).as_deref(), Some("ytsearch1:x"));
    assert_eq!(build_search_target("x", 999).as_deref(), Some("ytsearch15:x"));
}

#[test]
fn empty_query_has_no_target() {
    assert!(build_search_target("   \t ", 8).is_none());
    assert!(build_search_target("", 8).is_none());
}

#[test]
fn parse_skips_invalid_entries_and_duplicates() {
    let info = json!({"entries": [
        {"id": "aaa", "title": "Michael Jackson - Thriller", "duration": 357.0, "uploader": "MJ"},
        {"id": "aaa", "title": "Michael Jackson - Thriller (dup)"},
        {"id": "bbb", "title": "[Private video]"},
        {"title": "sin id"},
        {"id": "ccc", "title": "Otra canción", "channel": "Canal"},
    ]});
    let r = parse_search_results(&info);
    assert_eq!(r.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["aaa", "ccc"]);
    assert_eq!(r[0].duration_ms, 357_000);
    assert_eq!(r[0].path, "youtube:aaa");
}

#[test]
fn parse_without_entries_is_empty() {
    assert!(parse_search_results(&json!({})).is_empty());
}
