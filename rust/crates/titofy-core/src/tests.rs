use super::*;

#[test]
fn version_is_non_empty() {
    assert!(!VERSION.is_empty());
    assert!(["vulkan", "metal", "cpu"].contains(&active_gpu_backend()));
}

#[test]
fn gpu_enumeration_does_not_panic() {
    let devices = list_gpu_devices();
    for dev in devices {
        assert!(!dev.name.trim().is_empty());
        assert!(dev.vram_total_bytes >= dev.vram_free_bytes);
    }
}
