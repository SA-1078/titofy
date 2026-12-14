use super::*;

#[test]
fn separates_bass_mid_and_treble_musical_frequencies() {
    let sr = 44_100u32;
    let total = sr as usize; // 1 segundo
    let make_tone = |freq: f32| -> Vec<f32> {
        (0..total)
            .map(|i| (2.0 * PI * freq * i as f32 / sr as f32).sin() * 0.8)
            .collect()
    };

    // 1. Mezcla con tono grave (80 Hz) al inicio y agudo (6000 Hz) al final
    let mut pcm = vec![0.0_f32; total];
    let low_tone = make_tone(80.0);
    let high_tone = make_tone(6_000.0);
    pcm[..total / 2].copy_from_slice(&low_tone[..total / 2]);
    pcm[total / 2..].copy_from_slice(&high_tone[total / 2..]);

    let profile = stft_profile_from_pcm(&pcm, sr);
    assert_eq!(profile.num_bands, 32);
    assert!(!profile.bands_b64.is_empty());

    let raw = base64::engine::general_purpose::STANDARD
        .decode(&profile.bands_b64)
        .expect("base64");
    let n_frames = raw.len() / 32;
    assert!(n_frames > 70);

    // En el primer cuarto debe dominar el grave; en el último cuarto debe dominar el agudo
    let f_low = n_frames / 4;
    let f_high = (n_frames * 3) / 4;
    let bass_energy_early: u32 = raw[f_low * 32..f_low * 32 + 6].iter().map(|&v| v as u32).sum();
    let treble_energy_early: u32 = raw[f_low * 32 + 22..f_low * 32 + 32].iter().map(|&v| v as u32).sum();
    assert!(bass_energy_early > treble_energy_early);

    let bass_energy_late: u32 = raw[f_high * 32..f_high * 32 + 6].iter().map(|&v| v as u32).sum();
    let treble_energy_late: u32 = raw[f_high * 32 + 22..f_high * 32 + 32].iter().map(|&v| v as u32).sum();
    assert!(treble_energy_late > bass_energy_late);
}

#[test]
fn beat_time_uses_window_center() {
    // Frame 10 a 44.1 kHz: (10 * 512 + 1024) / 44100.
    let t = beat_time(10, 44_100);
    assert!((t - 6144.0 / 44_100.0).abs() < 1e-12);
    assert!(t > 10.0 * HOP_SIZE as f64 / 44_100.0);
}

#[test]
fn low_sample_rate_keeps_real_frame_duration() {
    let sr = 4_000u32;
    let pcm = vec![0.0_f32; 8_192];
    let profile = stft_profile_from_pcm(&pcm, sr);
    assert!((profile.frame_duration - HOP_SIZE as f64 / sr as f64).abs() < 1e-12);
}
