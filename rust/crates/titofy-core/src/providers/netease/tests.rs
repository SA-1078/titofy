use super::*;

#[test]
fn search_response_tolerates_null_fields() {
    let json = r#"{"result":{"songs":[{"id":1,"name":null,"dt":null,"ar":[{"name":null},{"name":"Ana"}]},
        {"id":2,"name":"Tema","dt":180000,"ar":null}]}}"#;
    let resp: SearchResponse = serde_json::from_str(json).expect("null debe tolerarse");
    let songs = resp.result.unwrap().songs;
    assert_eq!(songs.len(), 2);
    assert_eq!(songs[0].name, "");
    assert_eq!(songs[0].dt, 0);
    assert_eq!(songs[0].ar[1].name, "Ana");
    assert!(songs[1].ar.is_empty());
}

#[test]
fn search_response_tolerates_null_song_list() {
    let resp: SearchResponse = serde_json::from_str(r#"{"result":{"songs":null}}"#).unwrap();
    assert!(resp.result.unwrap().songs.is_empty());
}
