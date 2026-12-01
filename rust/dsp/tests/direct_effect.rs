//! Exercise the shipping C entry point, including when historical replay is enabled.
use electrobow_dsp::*;
use std::f64::consts::TAU;

const FULL: InstrumentControls = InstrumentControls {
    attack_ms: 50.,
    character: 1.,
    noise: 0.5,
    saturation: 0.5,
    spectral_movement: 0.5,
    out: 0.5,
};

fn render(rate: usize, input: &[f32], block: usize, settings: InstrumentControls) -> Vec<f32> {
    let h = eb_instrument_create(rate as f64, block as i32, 1);
    assert!(!h.is_null());
    let mut dst = input.to_vec();
    // SAFETY: the live exclusive handle processes one in-place mono slice at a time.
    unsafe {
        for chunk in dst.chunks_mut(block) {
            assert_eq!(
                eb_instrument_process(
                    h,
                    [chunk.as_ptr()].as_ptr(),
                    [chunk.as_mut_ptr()].as_ptr(),
                    chunk.len() as i32,
                    settings
                ),
                1
            );
        }
        eb_instrument_destroy(h);
    }
    dst
}

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|&v| f64::from(v).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
}

// Hann-windowed coherent projection at a known injected frequency.
fn component(signal: &[f32], rate: usize, hz: f64) -> f64 {
    let mut sum = [0.; 2];
    for (i, &v) in signal.iter().enumerate() {
        let w = 1. - (TAU * i as f64 / signal.len() as f64).cos();
        let (s, c) = (TAU * hz * i as f64 / rate as f64).sin_cos();
        sum[0] += w * f64::from(v) * s;
        sum[1] += w * f64::from(v) * c;
    }
    2. * sum[0].hypot(sum[1]) / signal.len() as f64
}

#[test]
fn full_character_keeps_each_string_in_chords_at_shipping_rates() {
    let cases: &[&[f64]] = &[
        &[110., 117.],
        &[82.41, 123.47, 164.82],
        &[130.81, 164.81, 196.],
        &[110., 130.81, 164.81],
        &[82.41, 123.47, 164.81, 207.65, 246.94, 329.63],
        &[73.42, 146.84, 220., 293.68],
        &[200., 800., 3000.],
    ];
    for rate in [22050, 44100, 48000, 88200, 96000, 176400, 192000] {
        for &tones in cases {
            let input: Vec<_> = (0..rate)
                .map(|i| {
                    tones
                        .iter()
                        .enumerate()
                        .map(|(k, f)| {
                            let p = TAU * f * i as f64 / rate as f64;
                            let level = 0.09 / (1. + 0.4 * k as f64);
                            level * (p.sin() + 0.17 * (3. * p + 0.3).sin())
                        })
                        .sum::<f64>() as f32
                })
                .collect();
            let wet = render(rate, &input, 127, FULL);
            for &f in tones {
                let ratio =
                    component(&wet[rate / 4..], rate, f) / component(&input[rate / 4..], rate, f);
                assert!((0.55..1.6).contains(&ratio), "{rate}, {f}: {ratio}");
            }
            assert!(component(&wet[rate / 4..], rate, tones[0] / 2.) < 0.008);
        }
    }
}

#[test]
fn sustain_supports_decay_preserves_dynamics_and_releases_on_mute() {
    let rate = 48000;
    let input: Vec<_> = (0..rate * 2)
        .map(|i| {
            let t = i as f64 / rate as f64;
            let level = if t < 1.4 {
                0.35 * (-3.5 * t).exp()
            } else {
                0.00015
            };
            (level * (TAU * 90. * t).sin()) as f32
        })
        .collect();
    let wet = render(rate, &input, 64, FULL);
    let slice = |a: f64, b: f64| (a * rate as f64) as usize..(b * rate as f64) as usize;
    for (a, b, lo, hi) in [
        (0., 0.008, 0.02, 0.55),
        (0.7, 0.8, 2., 5.2),
        (1.85, 2., 0.8, 1.15),
    ] {
        let r = slice(a, b);
        let gain = rms(&wet[r.clone()]) / rms(&input[r]);
        assert!((lo..hi).contains(&gain), "time {a} gain {gain}");
    }
    let soft: Vec<_> = input.iter().map(|x| x * 0.25).collect();
    let soft = render(rate, &soft, 17, FULL);
    let r = slice(0.1, 0.3);
    let ratio = rms(&wet[r.clone()]) / rms(&soft[r]);
    assert!((3.0..5.5).contains(&ratio));
}

#[test]
fn articulation_interpolation_and_partitioning_follow_source() {
    let rate = 48000;
    let input: Vec<_> = (0..rate)
        .map(|i| {
            let t = i as f64 / rate as f64;
            let low = 0.1 * (TAU * 97. * t).sin();
            let high = if t > 0.4 {
                0.14 * (TAU * (690. * t + 110. * t * t)).sin()
            } else {
                0.
            };
            (low + high) as f32
        })
        .collect();
    let dry = render(
        rate,
        &input,
        17,
        InstrumentControls {
            character: 0.,
            ..FULL
        },
    );
    let wet = render(rate, &input, 257, FULL);
    let half = render(
        rate,
        &input,
        1,
        InstrumentControls {
            character: 0.5,
            ..FULL
        },
    );
    for ((a, b), c) in dry.iter().zip(&wet).zip(half) {
        assert!((0.5 * (a + b) - c).abs() < 2e-7);
    }
    assert_eq!(wet, render(rate, &input, 16, FULL));
    let before = component(&wet[12000..18000], rate, 97.);
    let after = component(&wet[20000..26000], rate, 97.);
    assert!((0.8..1.2).contains(&(after / before)));
    let neutral = render(
        rate,
        &input,
        113,
        InstrumentControls {
            character: 0.,
            attack_ms: 0.,
            ..FULL
        },
    );
    assert!(neutral.iter().zip(input).all(|(a, b)| (a - b).abs() < 1e-7));
}

#[test]
fn pathological_samples_corners_and_recovery() {
    for rate in [1000, 8000, 44100, 192000, 384000] {
        let mut input = vec![0.; 4096];
        input[..8].copy_from_slice(&[
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::MAX,
            -f32::MAX,
            1e-38,
            1.,
            -1.,
        ]);
        for mask in 0..64 {
            let bit = |n| f64::from((mask >> n) & 1i32);
            let settings = InstrumentControls {
                attack_ms: 500. * bit(0),
                character: bit(1),
                noise: bit(2),
                saturation: bit(3),
                spectral_movement: bit(4),
                out: bit(5),
            };
            let wet = render(rate, &input, 64, settings);
            assert!(wet.iter().all(|v| v.is_finite() && v.abs() <= 0.980001));
            assert!(wet[4000..].iter().all(|v| v.abs() < 1e-7));
            if settings.out == 0. {
                assert!(wet.iter().all(|&v| v == 0.));
            }
        }
        assert_eq!(render(rate, &[0.; 1024], 17, FULL), [0.; 1024]);
    }
}
