use super::*;

#[test]
fn formats_and_parses_lrc_roundtrip() {
    let sample = "[ti:Cásate Conmigo]\n[ar:Silvestre Dangond]\n[00:00.00](intro)\n[00:14.50]Quiero decirte hoy\n[00:19.25]Que eres mi amor\n";
    let data = LyricData::from_lrc_string(
        sample,
        "",
        "",
        Some(210),
        LyricSource::OnlineSynced,
        Some("es".into()),
        None,
        Some("Fuente 1".into()),
    );
    assert_eq!(data.title, "Cásate Conmigo");
    assert_eq!(data.artist, "Silvestre Dangond");
    assert!(data.is_synced());
    assert_eq!(data.lines.len(), 3);
    assert_eq!(data.lines[1].end, Some(19.25));
    assert_eq!(data.lines[2].end, Some(210.0));

    let exported = data.to_lrc();
    assert!(exported.contains("[00:14.50]Quiero decirte hoy"));
    assert!(exported.contains("[00:19.25]Que eres mi amor"));
}

#[test]
fn timestamp_rounds_cleanly() {
    assert_eq!(to_lrc_timestamp(0.0), "00:00.00");
    assert_eq!(to_lrc_timestamp(65.432), "01:05.43");
    assert_eq!(to_lrc_timestamp(59.999), "01:00.00");
}

#[test]
fn from_lrc_string_handles_multitag_offset_and_credits() {
    let lrc = "{\"t\":0,\"c\":[{\"tx\":\"créditos\"}]}\n[offset:0]\n[00:30.00][00:10.00]Coro\n[00:20:00]Verso\n[120:00.00]Fin";
    let data = LyricData::from_lrc_string(
        lrc,
        "T",
        "A",
        Some(8000),
        LyricSource::OnlineSynced,
        None,
        None,
        None,
    );
    let starts: Vec<f64> = data.lines.iter().filter_map(|l| l.start).collect();
    assert_eq!(starts, vec![10.0, 20.0, 30.0, 7200.0]);
    assert_eq!(data.lines.len(), 4);
    assert_eq!(data.lines[0].end, Some(20.0));
    assert_eq!(data.lines[3].end, Some(8000.0));
}
