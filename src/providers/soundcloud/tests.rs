use super::waveform::normalize_waveform;

#[test]
fn normalize_waveform_scales_samples_to_unit_range() {
    assert_eq!(normalize_waveform(&[0.0, 2.0, 4.0]), vec![0.0, 0.5, 1.0]);
    assert_eq!(normalize_waveform(&[-1.0, 0.5, 1.0]), vec![0.0, 0.5, 1.0]);
    assert!(normalize_waveform(&[0.0, 0.0]).is_empty());
    assert!(normalize_waveform(&[]).is_empty());
}
