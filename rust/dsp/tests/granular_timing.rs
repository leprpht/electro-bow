//! Release-build wall-clock probe for both granular slots. This is intentionally
//! excluded from ordinary unit runs: callback timing depends on host load.
use electrobow_dsp::*;
use std::time::Instant;

#[test]
#[ignore = "allocates two five-minute stereo sources; run under the release profile"]
fn two_long_stereo_sources() {
    // All allocations, destruction and preparation are outside the timed span.
    // The sample handles move into the engine; each channel has exactly the
    // stated number of initialized floats before publication.
    unsafe {
        for rate in [44100, 48000, 96000] {
            let engine = eb_granular_create(f64::from(rate));
            assert!(!engine.is_null());
            for (slot, source_rate) in [44100, 48000].into_iter().enumerate() {
                let frames = source_rate * 300;
                let sample = eb_sample_create(source_rate as f64, frames as u64, 2);
                assert!(!sample.is_null());
                for channel in 0..2 {
                    let samples = std::slice::from_raw_parts_mut(
                        eb_sample_channel(sample, channel as i32),
                        frames,
                    );
                    for (i, sample) in samples.iter_mut().enumerate() {
                        *sample = (((i * 3 + channel * 53) % 103) as f32 - 50.) * 0.017;
                    }
                }
                assert!(eb_granular_swap_sample(engine, slot as i32, sample).is_null());
            }
            for block in [64, 512] {
                for dense in [false, true] {
                    let mut controls: [f32; 25] =
                        std::array::from_fn(|i| (*eb_granular_parameter(i as i32)).initial);
                    controls[8] = 1.;
                    for start in [9, 17] {
                        controls[start] = if dense { 750. } else { 50. };
                        controls[start + 1] = if dense { 50. } else { 4. };
                        controls[start + 4] = if dense { 100. } else { 0. };
                    }
                    eb_granular_reset(engine);
                    assert_eq!(eb_granular_set_freeze(engine, [1., 0.3, 0.7].as_ptr()), 1);
                    let mut left = [0.; 512];
                    let mut right = [0.; 512];
                    let channels = [left.as_mut_ptr(), right.as_mut_ptr()];
                    let mut micros = Vec::with_capacity((2 * rate / block) as usize);
                    for i in -rate / block..2 * rate / block {
                        left.fill(0.);
                        right.fill(0.);
                        if i % 8 == 0 {
                            controls[14] = if i & 8 == 0 { 85. } else { 35. };
                        }
                        let start = Instant::now();
                        let result = eb_granular_process(
                            engine,
                            channels.as_ptr(),
                            2,
                            block,
                            controls.as_ptr(),
                        );
                        let elapsed = start.elapsed().as_secs_f64() * 1e6;
                        assert_eq!(result, 1);
                        if i >= 0 {
                            micros.push(elapsed);
                        }
                    }
                    micros.sort_by(f64::total_cmp);
                    let p50 = micros[micros.len() / 2];
                    let p99 = micros[micros.len() * 99 / 100];
                    let max = *micros.last().unwrap();
                    let budget = 1e6 * f64::from(block) / f64::from(rate);
                    println!(
                        "rate={rate} block={block} dense={dense} p50={p50:.1} p99={p99:.1} max={max:.1} budget={budget:.1} us"
                    );
                }
            }
            eb_granular_destroy(engine);
        }
    }
}
