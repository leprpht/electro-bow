use super::*;
use crate::{ffi::heap_operations, *};
use std::ptr;

fn constant(rate: f64, seconds: f64, channels: i32) -> Box<Sample> {
    let mut sample = Sample::new(rate, (seconds * rate) as u64, channels).unwrap();
    for ch in 0..channels as usize {
        sample
            .channel_mut(ch)
            .unwrap()
            .fill(if ch == 0 { 0.75 } else { -0.5 });
    }
    Box::new(sample)
}
fn setup(rate: f64, sample: Option<Box<Sample>>, p: &[f32; COUNT]) -> Engine {
    let mut e = Engine::new(rate).unwrap();
    e.controls(p);
    e.swap(0, sample);
    e
}
fn process(e: &mut Engine, n: usize, amp: f32) -> Vec<f32> {
    (0..n)
        .map(|i| {
            let x = amp * (i as f32 * 0.12).sin();
            e.frame([x, x], false)[0] - x
        })
        .collect()
}
fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32).sqrt()
}
fn frozen() -> [f32; COUNT] {
    let mut p = defaults();
    p[8] = 1.;
    p[12] = 0.;
    p[14] = 0.;
    p
}

#[test]
fn silent_empty_or_muted_slots_pass_the_stereo_dry_samples() {
    for loaded in [false, true] {
        let mut p = frozen();
        p[16] = 0.;
        p[24] = 0.;
        let mut e = setup(48000., loaded.then(|| constant(48000., 1., 2)), &p);
        if loaded {
            e.swap(1, Some(constant(44100., 1., 1)));
        }
        for n in 0..24000 {
            let frame = [(n as f32 * 0.03).sin(), (n as f32 * 0.13).cos()];
            assert_eq!(e.frame(frame, false), frame);
        }
    }
}

#[test]
fn one_long_grain_keeps_source_frequency_across_host_rates_and_guitar_notes() {
    let mut p = frozen();
    p[9] = 720.;
    p[10] = 0.5;
    p[13] = 0.;
    let mut sample = constant(44100., 2., 2);
    for (i, s) in sample.channel_mut(0).unwrap().iter_mut().enumerate() {
        *s = (std::f32::consts::TAU * 440. * i as f32 / 44100.).sin();
    }
    for host in [32000., 48000., 96000.] {
        let mut e = setup(host, None, &p);
        e.swap(0, Some(sample));
        for guitar in [82.4, 329.6] {
            e.reset();
            let n = (host * 0.40) as usize;
            let mut rising = 0;
            let mut last = 0.;
            for i in 0..n {
                let dry = 0.1 * (std::f32::consts::TAU * guitar * i as f32 / host as f32).sin();
                let [left, right] = e.frame([dry, 0.], false);
                let wet = left - dry;
                if i > (host * 0.1) as usize {
                    rising += usize::from(wet >= 0. && last < 0.);
                    assert!(right < 0.);
                }
                last = wet;
            }
            assert!((rising as f32 / 0.30 - 440.).abs() < 4.);
        }
        sample = e.swap(0, None).unwrap();
    }
}

#[test]
fn downsampling_rejects_an_out_of_band_sine() {
    let level = |hz: f32| {
        let mut sample = constant(96000., 0.1, 1);
        for (i, s) in sample.channel_mut(0).unwrap().iter_mut().enumerate() {
            *s = (std::f32::consts::TAU * hz * i as f32 / 96000.).sin();
        }
        let filter = sample::select_filter(filters(), 2.);
        let out: Vec<_> = (32..4500)
            .map(|i| sample.read(2. * i as f64, filter)[0])
            .collect();
        rms(&out)
    };
    assert!(level(38000.) < 0.003 * level(4000.));
}

#[test]
fn controls_change_cadence_window_and_concurrent_grain_count_independently() {
    let measure = |density: f32, overlap: f32, size: f32| {
        let mut p = frozen();
        p[9] = size;
        p[10] = density;
        p[13] = overlap;
        let mut e = setup(12000., Some(constant(12000., 1., 1)), &p);
        e.restored = Some([1., 0.5, 0.5]);
        let mut total = 0;
        for _ in 0..24000 {
            e.frame([0.; 2], false);
            total += e.layers[0].active();
            assert!(e.layers[0].active() <= layer::CAPACITY);
        }
        (e.layers[0].admissions, total)
    };
    let sparse = measure(10., 0., 100.);
    let dense = measure(40., 0., 100.);
    let companions = measure(10., 100., 100.);
    let long = measure(10., 0., 500.);
    assert!(dense.0 >= 3 * sparse.0);
    assert!(companions.0 >= 2 * sparse.0 && companions.1 >= 2 * sparse.1);
    assert_eq!(long.0, sparse.0);
    assert!(long.1 > 3 * sparse.1);
    let stressed = measure(50., 100., 750.);
    // Full intensity asks for 150 arrivals/s and 112.5 steady-state voices.
    assert!(stressed.0 >= 290 && stressed.1 / 24000 > 85);
}

#[test]
fn tails_change_existing_grains_without_scheduling_extra_arrivals() {
    let measure = |tail: f32| {
        let mut p = frozen();
        p[9] = 700.;
        p[10] = 15.;
        p[2] = 15.;
        p[3] = tail;
        let mut e = setup(12000., Some(constant(12000., 1., 1)), &p);
        process(&mut e, 12000, 0.);
        p[8] = 0.;
        e.controls(&p);
        let wet = process(&mut e, 3600, 0.);
        (e.layers[0].admissions, rms(&wet[700..]))
    };
    let short = measure(5.);
    let long = measure(820.);
    assert_eq!(short.0, long.0);
    assert!(long.1 > 5. * short.1 + 0.001);
}

#[test]
fn release_times_change_arrivals_independently_of_hold_and_other_slot() {
    let measure = |global: f32, local: f32| {
        let mut p = frozen();
        p[2] = global;
        p[10] = 50.;
        p[18] = 50.;
        p[15] = local;
        let mut e = setup(12000., Some(constant(12000., 1., 1)), &p);
        e.swap(1, Some(constant(12000., 1., 1)));
        process(&mut e, 12000, 0.);
        let before = [e.layers[0].admissions, e.layers[1].admissions];
        p[8] = 0.;
        e.controls(&p);
        process(&mut e, 24000, 0.);
        [
            e.layers[0].admissions - before[0],
            e.layers[1].admissions - before[1],
        ]
    };
    let a = measure(300., 0.);
    let b = measure(300., 100.);
    let c = measure(1800., 100.);
    assert!(b[0] > a[0] + 5);
    assert_eq!(a[1], b[1]);
    assert!(c[0] > b[0] && c[1] > b[1]);
}

#[test]
fn noise_sensitivity_attack_response_dynamics_sustain_and_persistence() {
    fn analyze(index: usize, value: f32, amp: f32) -> (f32, f32, f32, f32) {
        let mut p = defaults();
        p[0] = 10.;
        p[7] = 0.;
        p[index] = value;
        let mut perf = Performance::default();
        let mut early = 0.;
        let mut plateau = 0.;
        let mut release_at = 0.;
        for ms in 0..650 {
            perf.observe(if ms < 400 { amp } else { 0. }, 0.);
            perf.update(0.001, &p);
            if ms < 12 {
                early += perf.strength;
            }
            if ms == 340 {
                plateau = perf.strength;
            }
            if ms >= 400 && perf.releasing && release_at == 0. {
                release_at = ms as f32;
            }
        }
        (early, plateau, release_at, perf.strength)
    }
    assert_eq!(analyze(4, 100., 0.0007).1, 0.);
    assert!(analyze(4, 90., 0.01).1 > 0.1 && analyze(4, 10., 0.01).1 == 0.);
    assert!(analyze(0, 2., 0.22).0 > 4. * analyze(0, 600., 0.22).0);
    let weak = analyze(5, 0., 0.2);
    let accented = analyze(5, 100., 0.2);
    assert!(accented.0 > 1.3 * weak.0 && (accented.1 - weak.1).abs() < 0.005);
    assert!(analyze(1, 90., 0.2).1 > 3. * analyze(1, 10., 0.2).1);
    let low = analyze(6, 0., 0.04);
    let high = analyze(6, 0., 0.4);
    assert!((low.1 - high.1).abs() < 0.001);
    assert!(analyze(6, 100., 0.4).1 > 2. * analyze(6, 100., 0.04).1);
    assert!(analyze(7, 150., 0.1).2 >= analyze(7, 0., 0.1).2 + 145.);
}

#[test]
fn freeze_captures_the_region_and_reconstructs_it_after_prepare_and_restore() {
    let mut p = frozen();
    p[11] = 95.;
    p[13] = 100.;
    let mut sample = constant(12000., 1., 1);
    sample.channel_mut(0).unwrap()[..6000].fill(-0.75);
    let mut e = setup(12000., Some(sample), &p);
    assert!(
        process(&mut e, 18000, 0.)[12000..]
            .iter()
            .copied()
            .sum::<f32>()
            > 100.
    );
    let context = e.frozen.unwrap();
    p[11] = 2.;
    e.controls(&p);
    e.prepare(16000.);
    assert!(
        process(&mut e, 16000, 0.)[8000..]
            .iter()
            .copied()
            .sum::<f32>()
            > 100.
    );
    let mut restored = setup(16000., e.swap(0, None), &p);
    restored.restored = Some(context);
    assert!(
        process(&mut restored, 16000, 0.)[8000..]
            .iter()
            .copied()
            .sum::<f32>()
            > 100.
    );
    assert_eq!(restored.frozen, Some(context));
}

#[test]
fn extreme_sources_stereo_mapping_and_one_frame_boundaries_remain_finite() {
    let mut e = setup(48000., None, &frozen());
    for length in [1, 2, 7, 23, 511] {
        let mut s = Sample::new(22050., length, 2).unwrap();
        s.channel_mut(0).unwrap().fill(6.);
        s.channel_mut(1).unwrap().fill(-6.);
        e.swap(0, Some(Box::new(s)));
        for _ in 0..16000 {
            let [l, r] = e.frame([0.75, -0.75], false);
            assert!(l.is_finite() && r.is_finite() && l <= 1.00001 && r >= -1.00001);
            let mono = e.frame([0.2; 2], true);
            assert!((mono[0] - 0.2).abs() < 0.00001);
        }
    }
}

#[test]
fn native_swap_render_reset_and_freeze_queries_do_no_heap_work() {
    unsafe {
        let engine = eb_granular_create(48000.);
        let first = eb_sample_create(44100., 96000, 1);
        let next = eb_sample_create(96000., 64000, 2);
        let mut data = [0.25; 127];
        let channels = [data.as_mut_ptr()];
        let p = frozen();
        let mut old = ptr::null_mut();
        let mut ctx = [0.; 3];
        let n = heap_operations(|| {
            assert!(eb_granular_swap_sample(engine, 0, first).is_null());
            for i in 0..200 {
                assert_eq!(
                    eb_granular_process(engine, channels.as_ptr(), 1, 127, p.as_ptr()),
                    1
                );
                if i == 80 {
                    old = eb_granular_swap_sample(engine, 0, next);
                }
                if i == 150 {
                    eb_granular_reset(engine);
                }
            }
            assert_eq!(eb_granular_get_freeze(engine, ctx.as_mut_ptr()), 1);
            assert_eq!(eb_granular_set_freeze(engine, ctx.as_ptr()), 1);
        });
        assert_eq!(n, 0);
        assert_eq!(old, first);
        eb_sample_destroy(old);
        eb_granular_destroy(engine);
    }
}

#[test]
fn invalid_ffi_inputs_are_rejected_without_processing_and_block_partitions_match() {
    unsafe {
        assert!(eb_sample_create(44100., u64::MAX, 2).is_null());
        assert!(eb_granular_create(f64::NAN).is_null());
        let streaming = |sizes: &[usize]| {
            let handle = eb_granular_create(48000.);
            let mut a = vec![0.12; 4096];
            let mut b = vec![-0.1; 4096];
            let mut p = frozen();
            let sample = eb_sample_create(48000., 65536, 1);
            std::slice::from_raw_parts_mut(eb_sample_channel(sample, 0), 65536).fill(0.42);
            assert!(eb_sample_channel(sample, 1).is_null());
            assert_eq!(eb_granular_swap_sample(handle, 2, sample), sample);
            assert!(eb_granular_swap_sample(handle, 0, sample).is_null());
            assert_eq!(eb_granular_prepare(handle, -1.), 0);
            let alias = [a.as_mut_ptr(), a.as_mut_ptr().add(3)];
            assert_eq!(
                eb_granular_process(handle, alias.as_ptr(), 2, 512, p.as_ptr()),
                0
            );
            assert_eq!(
                eb_granular_process(handle, ptr::null(), 2, 0, p.as_ptr()),
                1
            );
            p[16] = f32::NAN;
            let ptrs = [a.as_mut_ptr(), b.as_mut_ptr()];
            assert_eq!(
                eb_granular_process(handle, ptrs.as_ptr(), 2, 4096, p.as_ptr()),
                0
            );
            assert_eq!(a[0], 0.12);
            p[16] = 65.;
            let mut pos = 0;
            for size in sizes.iter().cycle() {
                let n = (*size).min(4096 - pos);
                let channels = [a.as_mut_ptr().add(pos), b.as_mut_ptr().add(pos)];
                assert_eq!(
                    eb_granular_process(handle, channels.as_ptr(), 2, n as i32, p.as_ptr()),
                    1
                );
                pos += n;
                if pos == 4096 {
                    break;
                }
            }
            eb_granular_destroy(handle);
            (a, b)
        };
        assert_eq!(streaming(&[4096]), streaming(&[1, 2, 17, 127, 997, 314]));
    }
}

#[test]
fn level_automation_is_smoothed_and_does_not_change_admissions() {
    fn sweep(mute: bool) -> (Vec<f32>, u64) {
        let mut p = frozen();
        // Keep this gain-ramp measurement below the linked headroom protector.
        p[16] = 18.;
        p[9] = 550.;
        p[10] = 50.;
        p[13] = 100.;
        let mut e = setup(48000., Some(constant(48000., 1., 1)), &p);
        e.restored = Some([1., 0.5, 0.5]);
        process(&mut e, 36000, 0.);
        if mute {
            p[16] = 0.;
        }
        e.controls(&p);
        let wet = process(&mut e, 18000, 0.);
        (wet, e.layers[0].admissions)
    }
    let (active, a) = sweep(false);
    let (muted, b) = sweep(true);
    assert_eq!(a, b);
    assert!(active[0] > 0.05 && muted[0] > 0.05);
    assert!(muted.windows(2).all(|s| (s[1] - s[0]).abs() < 0.001));
    assert!(rms(&active[14000..]) > 0.05 && rms(&muted[14000..]) < 1e-8);
}

#[test]
fn position_drift_and_texture_select_different_material_without_linking_slots() {
    fn probe(drift: f32, texture: f32) -> (Vec<f32>, Vec<f32>) {
        let mut p = defaults();
        p[0] = 10.;
        p[6] = 0.;
        // Isolate slot routing below the deliberately stereo-linked mix protector.
        p[16] = 30.;
        p[24] = 30.;
        p[11] = 40.;
        p[12] = drift;
        p[14] = texture;
        // A lives in the left channel; B lives in the right.
        let mut a = constant(8000., 2., 2);
        let mut b = constant(8000., 2., 2);
        for (i, s) in a.channel_mut(0).unwrap().iter_mut().enumerate() {
            *s = (i as f32 * 0.0007).sin();
        }
        a.channel_mut(1).unwrap().fill(0.);
        b.channel_mut(0).unwrap().fill(0.);
        let mut e = setup(8000., Some(a), &p);
        e.swap(1, Some(b));
        let (left, right): (Vec<_>, Vec<_>) = (0..24000)
            .map(|i| {
                let x = (i as f32 * 0.08).sin() * 0.22;
                let [l, r] = e.frame([x, x], false);
                (l - x, r - x)
            })
            .unzip();
        (left, right)
    }
    let (fixed, baseline) = probe(0., 0.);
    let (gradual, unaffected) = probe(100., 0.);
    let (scattered, independent) = probe(0., 100.);
    assert_eq!(baseline, unaffected);
    assert_eq!(baseline, independent);
    let distance = |x: &[f32], y: &[f32]| {
        x.iter().zip(y).map(|(a, b)| (a - b).abs()).sum::<f32>() / x.len() as f32
    };
    assert!(distance(&fixed, &gradual) > 0.008);
    assert!(distance(&fixed, &scattered) > 0.008);
    assert!(distance(&gradual, &scattered) > 0.008);
}

#[test]
fn restored_freeze_without_a_snapshot_captures_the_new_presets_positions() {
    let mut p = frozen();
    let mut e = setup(48000., None, &p);
    e.frame([0.; 2], false);
    let old = e.frozen.unwrap();
    p[11] = 5.;
    p[19] = 99.;
    e.controls(&p);
    e.clear_freeze();
    e.frame([0.; 2], false);
    let ctx = e.frozen.unwrap();
    assert_ne!(ctx, old);
    assert!((ctx[1] - 0.05).abs() < 0.0001 && (ctx[2] - 0.99).abs() < 0.0001);
}

#[test]
fn replacing_a_sounding_sample_crossfades_before_deferred_reclamation() {
    let mut p = frozen();
    p[9] = 200.;
    p[10] = 50.;
    p[13] = 100.;
    let mut e = setup(48000., Some(constant(48000., 1., 1)), &p);
    e.restored = Some([1., 0.4, 0.6]);
    let before = process(&mut e, 48000, 0.);
    let last = *before.last().unwrap();
    let mut next = constant(44100., 1., 1);
    next.channel_mut(0).unwrap().fill(-0.75);
    let old = e.swap(0, Some(next)).unwrap();
    assert_eq!(old.frames, 48000);
    drop(old);
    let after = process(&mut e, 24000, 0.);
    assert_eq!(last, after[0]);
    assert!(last > 0.1);
    assert!(after[..512].windows(2).all(|s| (s[1] - s[0]).abs() < 0.005));
    assert!(after[18000..].iter().all(|s| *s < -0.02));
}

#[test]
fn overlapping_grains_retain_the_harmonics_of_the_source_with_live_guitar_input() {
    let source_rate = 44100.;
    for host in [32000., 48000.] {
        let mut p = defaults();
        p[9] = 550.;
        p[10] = 43.;
        p[13] = 85.;
        for guitar in [82.4, 329.6] {
            let mut sample = constant(source_rate, 1., 1);
            for (i, x) in sample.channel_mut(0).unwrap().iter_mut().enumerate() {
                let phase = std::f64::consts::TAU * 220. * i as f64 / source_rate;
                *x = (0.4 * phase.sin() + 0.25 * (2. * phase).sin()) as f32;
            }
            let mut e = setup(host, Some(sample), &p);
            let wet: Vec<_> = (0..2 * host as usize)
                .map(|i| {
                    let dry =
                        (0.15 * (std::f64::consts::TAU * guitar * i as f64 / host).sin()) as f32;
                    e.frame([dry; 2], false)[0] - dry
                })
                .skip(host as usize)
                .collect();
            // Phase can vary between grains. Compare narrow-band energy across
            // the steady-state cloud in short windows so a phase change cannot cancel a tone.
            let band_energy = |hz: f64| {
                let size = (host * 0.25) as usize;
                wet.chunks_exact(size)
                    .map(|block| {
                        let mut re = 0.;
                        let mut im = 0.;
                        for (n, &x) in block.iter().enumerate() {
                            let phase = std::f64::consts::TAU * n as f64;
                            let window = 0.5 - 0.5 * (phase / size as f64).cos();
                            let (s, c) = (phase * hz / host).sin_cos();
                            re += f64::from(x) * window * c;
                            im += f64::from(x) * window * s;
                        }
                        re * re + im * im
                    })
                    .sum::<f64>()
            };
            for harmonic in [220., 440.] {
                let power = band_energy(harmonic);
                assert!(power > 0.01);
                assert!(
                    power > 8. * band_energy(harmonic * 2_f64.powf(-1. / 12.)),
                    "lower neighbor near {harmonic} Hz at host {host}, guitar {guitar}"
                );
                assert!(power > 8. * band_energy(harmonic * 2_f64.powf(1. / 12.)));
            }
        }
    }
}
