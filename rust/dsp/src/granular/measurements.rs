//! Offline metering of the same stereo frame path used by the VST3.
use super::*;
use std::io::Write;
use std::path::Path;

// Repository fixture: 48 kHz mono IEEE float WAV. Walk chunks so metadata is skipped.
fn guitar() -> Vec<f32> {
    let wav = include_bytes!("../../../../tools/validation/fixtures/acoustic/fsbs-E2_s1_01.wav");
    let mut pos = 12;
    while pos + 8 <= wav.len() {
        let size = u32::from_le_bytes(wav[pos + 4..pos + 8].try_into().unwrap()) as usize;
        if &wav[pos..pos + 4] == b"data" {
            return wav[pos + 8..pos + 8 + size]
                .as_chunks::<4>()
                .0
                .iter()
                .map(|x| 0.6 * f32::from_le_bytes(*x))
                .collect();
        }
        pos += 8 + size + size % 2;
    }
    panic!("missing audio");
}

fn source(slot: usize, rate: usize) -> Box<Sample> {
    let mut sample = Sample::new(rate as f64, (rate * 3) as u64, 2).unwrap();
    // Distinct low/middle/high registers and stereo harmonics at a known gain.
    for ch in 0..2 {
        let mut phase = 0.0_f64;
        for (i, x) in sample.channel_mut(ch).unwrap().iter_mut().enumerate() {
            let hz = [110., 293.66, 659.25][i / rate] * (1. + 0.5 * slot as f64);
            phase += std::f64::consts::TAU * hz / rate as f64;
            *x = (0.18 * phase.sin() + 0.06 * ((2 + ch) as f64 * phase).sin()) as f32;
        }
    }
    Box::new(sample)
}

#[derive(Default)]
struct Meter {
    power: f64,
    peak: f32,
    count: usize,
}
impl Meter {
    fn add(&mut self, frame: [f32; 2]) {
        for x in frame {
            self.power += f64::from(x).powi(2);
            self.peak = self.peak.max(x.abs());
            self.count += 1;
        }
    }
    fn rms(&self) -> f64 {
        (self.power / self.count as f64).sqrt()
    }
}

fn write_wav(path: &Path, frames: &[[f32; 2]]) {
    let mut file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    let bytes = frames.len() as u32 * 8;
    for part in [
        b"RIFF".as_slice(),
        &(36 + bytes).to_le_bytes(),
        b"WAVEfmt ",
        &16u32.to_le_bytes(),
        &3u16.to_le_bytes(),
        &2u16.to_le_bytes(),
        &48000u32.to_le_bytes(),
        &384000u32.to_le_bytes(),
        &8u16.to_le_bytes(),
        &32u16.to_le_bytes(),
        b"data",
        &bytes.to_le_bytes(),
    ] {
        file.write_all(part).unwrap();
    }
    for frame in frames {
        for x in frame {
            file.write_all(&x.to_le_bytes()).unwrap();
        }
    }
    file.flush().unwrap();
}

#[test]
#[ignore = "set EB_RENDER_DIR for offline stereo WAV stems and gain budget"]
fn render_gain_budget() {
    let directory = std::env::var("EB_RENDER_DIR").unwrap();
    let dir = Path::new(&directory);
    std::fs::create_dir_all(dir).unwrap();
    let mut dry = guitar();
    dry.resize(dry.len() + 48000, 0.);
    let silence = vec![0.; 6 * 48000];
    for (name, level) in [
        ("same-trim", 65.),
        ("default", PARAMETERS[16].initial),
        ("maximum", PARAMETERS[16].maximum),
        ("freeze", 100.),
    ] {
        let mut p = defaults();
        let input = if name == "freeze" {
            p[8] = 1.;
            for start in [9, 17] {
                p[start] = 320.;
                p[start + 1] = 30.;
                p[start + 4] = 70.;
                p[start + 5] = 60.;
            }
            &silence
        } else {
            &dry
        };
        p[16] = level;
        p[24] = level;
        let mut e = Engine::new(48000.).unwrap();
        e.controls(&p);
        for slot in 0..2 {
            let s = source(slot, [44100, 48000][slot]);
            let mut m = Meter::default();
            for i in 0..s.frames {
                m.add(s.read(i as f64, None));
            }
            println!("{name} source {slot} rms={:.6} peak={:.6}", m.rms(), m.peak);
            e.swap(slot, Some(s));
        }
        let mut meters: [Meter; 7] = Default::default();
        let mut sums = [0.; 8];
        let mut stems: [Vec<[f32; 2]>; 5] = Default::default();
        for &x in input {
            let output = e.frame([x; 2], false);
            let wet = output.map(|v| v - x);
            let [a, b] = &e.layers;
            let frames = [
                [x; 2],
                a.probe.output,
                b.probe.output,
                wet,
                output,
                a.probe.raw,
                b.probe.raw,
            ];
            for (m, f) in meters.iter_mut().zip(frames) {
                m.add(f);
            }
            for (stem, f) in stems.iter_mut().zip(frames) {
                stem.push(f);
            }
            for (s, v) in sums.iter_mut().zip([
                e.performance.strength,
                a.intensity,
                b.intensity,
                a.active() as f32,
                b.active() as f32,
                a.probe.normalization,
                b.probe.normalization,
                e.wet_limit,
            ]) {
                *s += f64::from(v);
            }
        }
        let n = stems[0].len() as f64;
        for ((stem, label), m) in stems
            .iter()
            .zip(["dry", "a", "b", "wet", "mix"])
            .zip(&meters)
        {
            write_wav(&dir.join(format!("{name}-{label}.wav")), stem);
            println!("{name} {label} rms={:.6} peak={:.6}", m.rms(), m.peak);
        }
        println!(
            "{name} raw RMS A/B {:.6} {:.6}, raw peaks {:.6} {:.6}, mean [performance, admissions envelopes A/B, active A/B, compensation A/B, headroom] {:?}, grains/s {:.3} {:.3}",
            meters[5].rms(),
            meters[6].rms(),
            meters[5].peak,
            meters[6].peak,
            sums.map(|v| v / n),
            e.layers[0].admissions as f64 * 48000. / n,
            e.layers[1].admissions as f64 * 48000. / n
        );
    }
}

#[test]
fn frozen_silence_still_schedules_and_live_level_preserves_dry() {
    let mut p = defaults();
    p[8] = 1.;
    let mut engine = Engine::new(12000.).unwrap();
    engine.controls(&p);
    engine.swap(0, Some(source(0, 12000)));
    let mut wet = Meter::default();
    for _ in 0..24000 {
        wet.add(engine.frame([0.; 2], false));
    }
    assert!(wet.rms() > 0.005 && engine.layers[0].admissions > 5);
    p[16] = 0.;
    engine.controls(&p);
    for _ in 0..12000 {
        engine.frame([0.1, -0.2], false);
    }
    assert_eq!(engine.frame([0.1, -0.2], false), [0.1, -0.2]);
}

struct Sweep {
    audio: Vec<f32>,
    other: Vec<f32>,
    metric: f64,
    coverage: f64,
    amplitude_range: f32,
    interval_range_ms: f64,
    rms: f64,
    peak: f32,
}

// Pan each source to a separate lane. Both see the same sidechain and run their
// own clock. Each pass moves one live parameter after both clocks are running.
fn measure_control(slot: usize, control: usize, fraction: f32, freeze: bool) -> Sweep {
    const RATE: usize = 12000;
    let mut p = defaults();
    p[0] = 4.;
    p[1] = 100.;
    p[2] = 1200.;
    p[5] = 0.;
    p[6] = 0.;
    p[7] = 0.;
    p[8] = f32::from(freeze);
    let mut engine = Engine::new(RATE as f64).unwrap();
    for i in 0..2 {
        let start = 9 + 8 * i;
        p[start..start + 8].copy_from_slice(&[160., 32., 50., 0., 0., 0., 50., 45.]);
        let mut sample = source(i, RATE);
        sample.channel_mut(1 - i).unwrap().fill(0.);
        for x in sample.channel_mut(i).unwrap() {
            *x *= 0.6;
        }
        engine.swap(i, Some(sample));
    }
    let input = |i: usize| {
        if freeze {
            0.
        } else {
            0.12 * (i as f32 * 0.091).sin()
        }
    };
    engine.controls(&p);
    for i in 0..RATE {
        engine.frame([input(i); 2], false);
    }
    let index = 9 + 8 * slot + control;
    let spec = &PARAMETERS[index];
    p[index] = spec.minimum + (spec.maximum - spec.minimum) * fraction.powf(1. / spec.skew);
    engine.controls(&p);
    // Let automation settle and old grains finish. Release is evaluated from note-off.
    for i in 0..RATE {
        engine.frame([input(i); 2], false);
    }
    let mut audio = Vec::new();
    let mut other = Vec::new();
    let mut positions = Vec::new();
    let mut durations = 0.;
    let mut concurrent = 0.;
    let mut covered = 0;
    let mut min_amp = f32::MAX;
    let mut max_amp = 0_f32;
    let mut launches = Vec::new();
    let mut meter = Meter::default();
    let count = 8 * RATE;
    let before = engine.layers[slot].admissions;
    for i in 0..count {
        let x = if control == 6 { 0. } else { input(i) };
        let prev = engine.layers[slot].admissions;
        let f = engine.frame([x; 2], false);
        assert_eq!(engine.wet_limit, 1.);
        let l = &engine.layers[slot];
        concurrent += l.active() as f64;
        covered += usize::from(l.probe.envelope_energy >= 0.25);
        if l.admissions != prev {
            launches.push(i);
            min_amp = min_amp.min(l.probe.amplitude);
            max_amp = max_amp.max(l.probe.amplitude);
            positions.push(l.probe.start / (3 * RATE) as f64);
            durations += f64::from(l.probe.duration) * 1000. / RATE as f64;
        }
        let wet = f[slot] - x;
        audio.push(wet);
        other.push(f[1 - slot] - x);
        meter.add([wet; 2]);
    }
    let n = (engine.layers[slot].admissions - before) as f64;
    let mean = positions.iter().sum::<f64>() / n;
    let metric = match control {
        0 => durations / n,
        1 => n / 8.,
        2 => mean,
        3 => {
            positions.iter().copied().fold(f64::MIN, f64::max)
                - positions.iter().copied().fold(f64::MAX, f64::min)
        }
        4 => concurrent / count as f64,
        5 => (positions.iter().map(|p| (p - mean).powi(2)).sum::<f64>() / n).sqrt(),
        6 => n,
        7 => meter.rms(),
        _ => unreachable!(),
    };
    let intervals = launches.windows(2).map(|w| w[1] - w[0]);
    let range = intervals.clone().max().unwrap() - intervals.min().unwrap();
    Sweep {
        coverage: covered as f64 / count as f64,
        amplitude_range: max_amp - min_amp,
        interval_range_ms: range as f64 * 1000. / RATE as f64,
        audio,
        other,
        metric,
        rms: meter.rms(),
        peak: meter.peak,
    }
}

#[test]
fn both_slots_five_point_live_audio_sweeps() {
    for freeze in [false, true] {
        for slot in 0..2 {
            for (control, name) in [
                "size_ms",
                "grains_per_s",
                "mean_start",
                "drift_span",
                "active",
                "scatter_sd",
                "release_arrivals",
                "level_rms",
            ]
            .into_iter()
            .enumerate()
            {
                if freeze && (control == 3 || control == 6) {
                    continue;
                }
                let mut previous: Option<Sweep> = None;
                for step in 0..=4 {
                    let result = measure_control(slot, control, step as f32 * 0.25, freeze);
                    let mut delta = 0.;
                    if let Some(prev) = &previous {
                        assert!(
                            prev.other == result.other,
                            "cross-slot change {slot} {name}"
                        );
                        delta = (prev
                            .audio
                            .iter()
                            .zip(&result.audio)
                            .map(|(a, b)| f64::from(a - b).powi(2))
                            .sum::<f64>()
                            / result.audio.len() as f64)
                            .sqrt();
                        assert!(
                            delta > 0.0005,
                            "no rendered change {slot} {name} {step}: {delta}"
                        );
                        assert!(
                            result.metric > prev.metric + 1e-5,
                            "non-increasing {slot} {name} {step}: {} -> {}",
                            prev.metric,
                            result.metric
                        );
                    }
                    if control == 0 && step == 4 {
                        // Long overlapping windows on a pitched source used to
                        // cancel at regular hops, even with ample layer gain.
                        assert!(result.rms > 0.006);
                    }
                    if control == 7 && step == 0 {
                        assert_eq!(result.peak, 0.);
                    }
                    println!(
                        "sweep,{freeze},{slot},{name},{step},{:.6},{:.6},{:.6},{delta:.6},{:.6},{:.6},{:.6}",
                        result.metric,
                        result.rms,
                        result.peak,
                        result.coverage,
                        result.amplitude_range,
                        result.interval_range_ms
                    );
                    previous = Some(result);
                }
            }
        }
    }
}

#[test]
fn two_layers_can_balance_or_exceed_the_recorded_guitar() {
    for (a, b) in [(0., 0.), (250., 0.), (0., 250.), (100., 100.), (250., 250.)] {
        let mut e = Engine::new(48000.).unwrap();
        let mut p = defaults();
        p[16] = a;
        p[24] = b;
        e.controls(&p);
        e.swap(0, Some(source(0, 44100)));
        e.swap(1, Some(source(1, 48000)));
        let mut dry = Meter::default();
        let mut wet = Meter::default();
        for x in guitar().into_iter().chain(std::iter::repeat_n(0., 48000)) {
            let frame = e.frame([x; 2], false);
            assert!(frame.iter().all(|v| v.abs() <= 1.000001));
            dry.add([x; 2]);
            wet.add(frame.map(|v| v - x));
        }
        if a + b == 0. {
            assert_eq!(wet.peak, 0.);
        } else if a == 100. {
            assert!((wet.rms() / dry.rms()).log10().abs() * 20. < 3.);
        } else {
            assert!(wet.rms() > dry.rms());
        }
    }
}

#[test]
fn dense_short_sparse_long_and_full_clouds_stay_within_budgeted_voices() {
    const RATE: usize = 12000;
    for (size, density, overlap, occupancy) in [
        (12., 50., 100., 1.8),
        (750., 0.5, 0., 0.375),
        (750., 50., 100., 112.5),
    ] {
        let mut p = defaults();
        p[8] = 1.;
        let mut e = Engine::new(RATE as f64).unwrap();
        for slot in 0..2 {
            let start = 9 + 8 * slot;
            p[start] = size;
            p[start + 1] = density;
            p[start + 4] = overlap;
            p[start + 5] = 100.;
            p[start + 7] = PARAMETERS[start + 7].maximum;
            let mut s = source(slot, RATE);
            for ch in 0..2 {
                for x in s.channel_mut(ch).unwrap() {
                    *x *= 4.;
                }
            }
            e.swap(slot, Some(s));
        }
        e.controls(&p);
        e.restored = Some([1., 0.35, 0.65]);
        let mut total = [0; 2];
        let mut min_headroom = 1_f32;
        for i in 0..RATE * 10 {
            let dry = 0.55 * (i as f32 * 0.031).sin();
            let output = e.frame([dry, -dry], false);
            assert!(output.iter().all(|x| x.is_finite() && x.abs() <= 1.000001));
            if i >= RATE * 2 {
                for (n, l) in total.iter_mut().zip(&e.layers) {
                    *n += l.active();
                }
                min_headroom = min_headroom.min(e.wet_limit);
            }
        }
        for n in total {
            let actual = n as f64 / (8 * RATE) as f64;
            assert!(
                (actual - occupancy).abs() < 0.18 * occupancy,
                "{size} ms, {density} Hz: {actual} voices"
            );
        }
        if density == 50. {
            assert!(min_headroom < 0.9);
        }
    }
}

#[test]
fn drift_uses_wall_time_and_freeze_pauses_it_at_each_rate() {
    let mut positions = Vec::new();
    for rate in [32000, 44100, 96000] {
        let mut p = defaults();
        p[11] = 50.;
        p[12] = 100.;
        let mut e = Engine::new(rate as f64).unwrap();
        e.controls(&p);
        for _ in 0..rate {
            e.frame([0.1; 2], false);
        }
        p[8] = 1.;
        e.controls(&p);
        for _ in 0..rate / 100 {
            e.frame([0.; 2], false);
        }
        let held = e.frozen.unwrap();
        for _ in 0..rate {
            e.frame([0.; 2], false);
        }
        assert_eq!(e.frozen, Some(held));
        positions.push(held[1]);
    }
    assert!(positions.iter().all(|p| (*p - 0.843).abs() < 0.002));
}
