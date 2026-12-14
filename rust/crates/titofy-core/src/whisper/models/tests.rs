use super::*;

#[test]
fn model_digest_rejects_truncated_and_corrupt_downloads() {
    let spec = model_spec("base");
    assert!(verify_model_digest(spec, spec.size_bytes, spec.sha256).is_ok());
    // Truncado: antes bastaba con superar 100 MB.
    assert!(verify_model_digest(spec, 120_000_000, spec.sha256).is_err());
    // Tamaño correcto pero contenido distinto.
    assert!(verify_model_digest(spec, spec.size_bytes, &"0".repeat(64)).is_err());
}

#[test]
fn every_model_has_a_valid_sha256() {
    for m in SUPPORTED_MODELS {
        assert_eq!(m.sha256.len(), 64, "{}", m.id);
        assert!(m.sha256.chars().all(|c| c.is_ascii_hexdigit()), "{}", m.id);
        assert!(m.size_bytes > 100_000_000, "{}", m.id);
    }
}

#[test]
fn canonicalizes_turbo_aliases_to_fp16_ggml() {
    assert_eq!(canonical_model_id("large-v3-turbo"), "turbo");
    assert_eq!(canonical_model_id("turbo"), "turbo");
    assert_eq!(model_spec("turbo").filename, "ggml-large-v3-turbo.bin");
    assert_eq!(model_spec("small").filename, "ggml-small.bin");
    assert_eq!(model_spec("base").filename, "ggml-base.bin");
}
