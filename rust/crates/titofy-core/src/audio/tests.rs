use super::*;

#[test]
fn resamples_44100_sine_to_16000() {
    let sr = 44_100u32;
    let input: Vec<f32> = (0..sr as usize)
        .map(|i| (2.0 * std::f32::consts::PI * 440.0 * i as f32 / sr as f32).sin())
        .collect();
    let out = resample_mono(&input, sr, 16_000).expect("resample");
    assert!((out.len() as i64 - 16_000).abs() < 64);
}

#[test]
fn downmix_excludes_lfe_channel() {
    // 5.1: L R C LFE Ls Rs. El LFE (canal 3) no debe contaminar el mono.
    let mask = channel_mix_mask(Channels::FRONT_LEFT
        | Channels::FRONT_RIGHT
        | Channels::FRONT_CENTRE
        | Channels::LFE1
        | Channels::REAR_LEFT
        | Channels::REAR_RIGHT);
    assert_eq!(mask, vec![true, true, true, false, true, true]);
    let frame = [0.1, 0.1, 0.1, 1.0, 0.1, 0.1];
    assert!((downmix_frame(&frame, &mask) - 0.1).abs() < 1e-6);
}

#[test]
fn downmix_stereo_is_plain_average() {
    let mask = channel_mix_mask(Channels::FRONT_LEFT | Channels::FRONT_RIGHT);
    assert_eq!(mask, vec![true, true]);
    assert!((downmix_frame(&[0.2, 0.6], &mask) - 0.4).abs() < 1e-6);
}
