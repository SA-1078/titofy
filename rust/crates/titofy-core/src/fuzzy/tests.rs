use super::*;

#[test]
fn fuzzy_metrics_match_expected_ranges() {
    assert!((ratio("silvestre dangond", "silvestre dangond") - 100.0).abs() < 0.01);
    assert!(partial_ratio("dangond", "silvestre dangond y nicky jam") > 99.0);
    assert!(token_sort_ratio("jam nicky", "nicky jam") > 99.0);
    assert!(token_set_ratio("silvestre dangond", "silvestre dangond nicky jam") > 99.0);
}

#[test]
fn partial_ratio_scores_edge_windows() {
    // La cadena corta solo coincide con un recorte en el borde de la larga.
    // Ventana completa "cdefxy" puntúa ~66; el recorte de borde "cdef" puntúa 80.
    let s = partial_ratio("abcdef", "cdefxyzw");
    assert!(s > 75.0, "borde inicial: {s}");
    let s = partial_ratio("abcdef", "xyzwabcd");
    assert!(s > 75.0, "borde final: {s}");
    assert!(partial_ratio("xyz", "abc") < 10.0);
}
