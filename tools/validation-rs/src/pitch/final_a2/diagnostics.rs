use super::*;
use crate::{identity::resources, observation::float_wav};
use std::{hint::black_box, time::Instant};
const LICENSED: [(&str, Option<f64>); 3] = [
    ("fsbs-E2_s1_soft_01.wav", Some(82.41)),
    ("techs-P1-132.wav", Some(196.)),
    ("techs-P1-Bendings.wav", None),
];
fn auditions(dir: &Path) -> Result<()> {
    let source = Path::new("tools/validation/fixtures/acoustic");
    fs::copy(source.join("ATTRIBUTION.md"), dir.join("ATTRIBUTION.md"))?;
    let exe = crate::replay::build(dir, None)?;
    let mut rows = Vec::new();
    for (file, note) in LICENSED {
        let path = source.join(file);
        let hash = crate::evidence::digest(&path)?;
        ensure(
            fs::read_to_string(source.join("SHA256SUMS"))?
                .lines()
                .any(|s| s == format!("{hash}  {}", path.display())),
            "licensed DI hash",
        )?;
        fs::copy(&path, dir.join(file))?;
        let mut reader = hound::WavReader::open(path)?;
        let rate = reader.spec().sample_rate;
        let mut lane = actual::Lane::prepare(rate.into()).unwrap();
        let mut frames = BufWriter::new(fs::File::create(dir.join(format!("{file}.tsv")))?);
        writeln!(
            frames,
            "end\tfirst\thz\tquality\tfast\tstart\tfollow\trejection"
        )?;
        let mut controls = Vec::new();
        let mut leading = 0;
        let mut pitch = None;
        let mut observed = Vec::new();
        for v in reader.samples::<f32>() {
            if let Some(f) = lane.push(f64::from(v?)) {
                let above = f.fast >= 0.004;
                writeln!(
                    frames,
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:?}",
                    f.end,
                    f.first,
                    f.hz.map(|v| v.to_string()).unwrap_or_default(),
                    f.quality,
                    f.fast,
                    f.start && above,
                    f.follow && above,
                    f.rejection
                )?;
                if f.start && above {
                    pitch = f.hz;
                    observed.push(f.hz.unwrap());
                }
            }
            // Engineering audition: one isolated injected stroke, with last
            // supported Hz held until the end. No gesture or live I1 events.
            if let Some(hz) = pitch {
                for v in [hz, 0.1, 1.8 * 0.1 / 1.65] {
                    controls.extend(v.to_le_bytes());
                }
            } else {
                leading += 1;
            }
        }
        frames.flush()?;
        ensure(!observed.is_empty(), "licensed DI evidence")?;
        observed.sort_by(f64::total_cmp);
        let median = percentile(&observed, 0.5);
        rows.push(json!({"file":file,"sha256":hash,"first_sample":leading,"accepted":observed.len(),"median_hz":median,"nominal_note_cents":note.map(|hz|1200.*(median/hz).log2())}));
        if note.is_some() {
            let output =
                crate::electrical::carrier::scheduled(&exe, rate, controls.len() / 24, &controls)?;
            let mut wet = vec![0.; leading];
            wet.extend(output.iter().map(|r| r[26] as f32));
            fs::write(dir.join(format!("bowed-{file}")), float_wav(rate, &wet))?;
        }
    }
    fs::remove_file(exe)?;
    crate::evidence::atomic(&dir.join("licensed.json"), &json!(rows))
}
fn benchmark() -> Result<Value> {
    let mut results = Vec::new();
    for rate in [32000, 39999, 48000, 192000] {
        let (mut lane, prepared) =
            resources::measure(|| actual::Lane::prepare(rate as f64).unwrap());
        let d = rate / 8000;
        let hop = d * (0.005 * rate as f64 / d as f64).round() as usize;
        let mut ns: [Vec<u64>; 4] = std::array::from_fn(|_| Vec::with_capacity(rate));
        let input: Vec<_> = (0..rate)
            .map(|i| {
                let p = TAU * i as f64 * 110. / rate as f64;
                match 4 * i / rate {
                    0 => 0.08 * p.sin() + 0.35 * (2. * p).sin(),
                    1 => (1..=6)
                        .map(|j| 0.08 * (p * 1230.77 / 110. * f64::from(j)).sin())
                        .sum(),
                    2 => 0.15 * ((p * 196. / 110.).sin() + (p * 277.18 / 110.).sin()),
                    _ => 0.,
                }
            })
            .collect();
        let (_, ops) = resources::measure(|| {
            for (i, &x) in input.iter().enumerate() {
                let start = Instant::now();
                let frame = black_box(lane.push(black_box(x)));
                let dt = start.elapsed().as_nanos() as u64;
                let class = if frame.is_some() {
                    2
                } else if (i + 1) % d == 0 {
                    1
                } else {
                    0
                };
                ns[class].push(dt);
                if frame.is_some_and(|f| f.valid) {
                    let t = Instant::now();
                    let _ = black_box(lane.select());
                    ns[3].push(t.elapsed().as_nanos() as u64);
                }
            }
            lane.reset(2, 0);
        });
        ensure(ops[..3] == [0; 3], "live A2 heap operations")?;
        let timings = ns.map(|mut v| {
            v.sort_unstable();
            json!({"samples":v.len(),"median_ns":v[v.len()/2],"max_ns":v.last()})
        });
        lane.reset(2, 0);
        let mut ordinary_ns = 0u64;
        let mut ordinary_ticks = 0;
        for chunk in input.chunks_exact(d) {
            let start = Instant::now();
            for &x in &chunk[..d - 1] {
                black_box(lane.push(x));
            }
            ordinary_ns += start.elapsed().as_nanos() as u64;
            ordinary_ticks += d - 1;
            black_box(lane.push(chunk[d - 1]));
        }
        let mut blocks = Vec::new();
        for b in [1, 16, 64, 127] {
            lane.reset(3, 0);
            let mut worst = 0;
            for chunk in input.chunks(b) {
                let t = Instant::now();
                for &x in chunk {
                    black_box(lane.push(black_box(x)));
                }
                worst = worst.max(t.elapsed().as_nanos() as u64);
            }
            blocks.push(json!({"block":b,"max_ns":worst}));
        }
        #[cfg(unix)]
        let stack = resources::stack::watermark(|| {
            for &x in &input {
                black_box(lane.push(x));
            }
        })?;
        #[cfg(not(unix))]
        let stack: Option<usize> = None;
        results.push(json!({"fs":rate,"hop":hop,"ordinary_batch_ns_per_tick":ordinary_ns as f64/ordinary_ticks as f64,"prepared_requested":prepared[3]+size_of::<actual::Lane>(),"allocator_usable":prepared[4],"live_ops":&ops[..3],"worker_stack_bytes":stack,"ordinary_emission_hop_selector":timings,"blocks":blocks}));
    }
    Ok(json!(results))
}
fn lifecycle() -> Result<Value> {
    let n = 96000;
    let mut phase = 0.;
    let mut input = Vec::new();
    for i in 0..n {
        let hz = match i / 4800 {
            0..3 => 82.41,
            3..6 => 440.,
            6..9 => 110.,
            9..11 => 110. * (1. + (i - 43200) as f64 / 9600.),
            _ => 196.,
        };
        phase += TAU * hz / 48000.;
        input.push(if i == 60001 {
            f64::NAN
        } else if i == 60002 {
            f64::INFINITY
        } else if (62500..77000).contains(&i) {
            0.
        } else {
            0.1 * phase.sin() + 0.3 * (3. * phase + 0.31).sin()
        });
    }
    let replay = |blocks: &[usize]| {
        let mut lane = actual::Lane::prepare(48000.).unwrap();
        let mut frames = Vec::new();
        let mut i = 0;
        for &b in blocks.iter().cycle() {
            if i == n {
                break;
            }
            let end = (i + b).min(n);
            for (j, &x) in input[i..end].iter().enumerate() {
                if i + j == 48001 {
                    lane.reset(2, 48001);
                }
                if let Some(f) = lane.push(x) {
                    frames.push(f);
                }
            }
            i = end;
        }
        frames
    };
    let frames = replay(&[1]);
    for blocks in [&[64][..], &[0, 1, 17, 127, 8193]] {
        ensure(frames == replay(blocks), "partition parity")?;
    }
    let mut paired = [
        actual::Lane::prepare(48000.).unwrap(),
        actual::Lane::prepare(48000.).unwrap(),
    ];
    let mut cursor = 0;
    for (i, &x) in input.iter().enumerate() {
        if i == 48001 {
            paired[0] = actual::Lane::prepare(48000.).unwrap();
            paired[0].reset(2, i as u64);
        }
        if let Some(left) = paired[0].push(x) {
            ensure(left == frames[cursor], "reprepare and stereo")?;
            cursor += 1;
        }
        if let Some(right) = paired[1].push(0.) {
            ensure(
                right.hz.is_none() && right.generation == 0,
                "cross-lane state",
            )?;
        }
    }
    for f in &frames {
        if (60003..61500).contains(&f.end) {
            ensure(!f.valid && f.hz.is_none(), "invalid source support")?;
        }
        if (70000..77000).contains(&f.end) {
            ensure(!f.start, "silence")?;
        }
    }
    let recovered = frames
        .iter()
        .find(|f| {
            f.end > 77000
                && f.start
                && f.fast >= 0.001
                && f.hz.is_some_and(|h| (h - 196.).abs() < 1.)
        })
        .ok_or("signal return")?;
    let mut segments = Vec::new();
    for (start, end, hz) in [
        (0, 14400, 82.41),
        (14400, 28800, 440.),
        (28800, 43200, 110.),
        (52800, 60000, 196.),
    ] {
        let valid: Vec<_> = frames
            .iter()
            .filter(|f| f.end >= start + 2400 && f.end < end)
            .collect();
        ensure(
            !valid.is_empty()
                && valid.iter().all(|f| {
                    f.start && f.hz.is_some_and(|v| (1200. * (v / hz).log2()).abs() < 25.)
                }),
            "upper harmonic and transition coverage",
        )?;
        segments.push(json!({"from":start,"until":end,"hz":hz,"steady_frames":valid.len()}));
    }
    Ok(
        json!({"frames":frames.len(),"return_ms":(recovered.end-77000) as f64/48.,"segments":segments}),
    )
}
pub(super) fn run(dir: &Path) -> Result<()> {
    crate::evidence::atomic(&dir.join("lifecycle.json"), &lifecycle()?)?;
    crate::evidence::atomic(&dir.join("probes.json"), &probes()?)?;
    auditions(dir)?;
    crate::evidence::atomic(&dir.join("timings.json"), &benchmark()?)
}
pub(super) fn inspect(dir: &Path) -> Result<()> {
    ensure(
        crate::evidence::strict(&fs::read(dir.join("probes.json"))?)? == probes()?,
        "adversarial and expressive inventory",
    )?;
    let oracle = crate::evidence::strict(&fs::read(dir.join("oracle.json"))?)?;
    ensure(
        oracle["scored_hops"] == 175924
            && oracle["max_abs_d_cmnd_hz_quality"]
                .as_array()
                .is_some_and(|v| {
                    v.len() == 4
                        && v.iter()
                            .zip([1e-8, 1e-5, 1e-6, 1e-7])
                            .all(|(a, b)| a.as_f64().is_some_and(|a| (0.0..b).contains(&a)))
                }),
        "direct oracle inventory",
    )?;
    let licensed = crate::evidence::strict(&fs::read(dir.join("licensed.json"))?)?;
    ensure(
        licensed
            .as_array()
            .is_some_and(|v| v.len() == LICENSED.len()),
        "licensed inventory",
    )?;
    ensure(
        dir.join("di.tsv").is_file()
            && fs::read(dir.join("ATTRIBUTION.md"))?
                == include_bytes!("../../../../validation/fixtures/acoustic/ATTRIBUTION.md"),
        "DI trajectory and credits",
    )?;
    let timings = crate::evidence::strict(&fs::read(dir.join("timings.json"))?)?;
    ensure(
        timings.as_array().is_some_and(|v| v.len() == 4),
        "timing rate inventory",
    )?;
    for (i, rate) in [32000, 39999, 48000, 192000].into_iter().enumerate() {
        let r = &timings[i];
        let d = rate / 8000;
        let hop = d * (0.005 * rate as f64 / d as f64).round() as usize;
        let w = (rate as f64 / d as f64 / 65.).ceil() as usize;
        let hops = rate / hop;
        let counts = [
            rate - rate / d,
            rate / d - hops,
            hops,
            hops - ((2 * w + 1) * d - 1) / hop,
        ];
        ensure(
            r["hop"] == hop
                && r["ordinary_batch_ns_per_tick"]
                    .as_f64()
                    .is_some_and(|v| v > 0.)
                && r["allocator_usable"]
                    .as_u64()
                    .is_some_and(|v| v > 0 || !cfg!(target_os = "macos"))
                && r.get("worker_stack_bytes").is_some_and(|v| {
                    if cfg!(unix) {
                        v.as_u64().is_some_and(|n| n > 0 && n <= 1024 * 1024)
                    } else {
                        v.is_null()
                    }
                })
                && r["blocks"].as_array().is_some_and(|rows| {
                    rows.len() == 4
                        && rows.iter().zip([1, 16, 64, 127]).all(|(v, b)| {
                            v["block"] == b && v["max_ns"].as_u64().is_some_and(|n| n > 0)
                        })
                }),
            "registered resource measurements",
        )?;
        ensure(
            r["fs"] == rate
                && r["live_ops"] == json!([0, 0, 0])
                && r["prepared_requested"].as_u64().is_some_and(|n| n > 0)
                && r["ordinary_emission_hop_selector"]
                    .as_array()
                    .is_some_and(|v| {
                        v.len() == 4
                            && v.iter().zip(counts).all(|(r, n)| {
                                r["samples"] == n
                                    && r["median_ns"].as_u64().is_some_and(|m| {
                                        r["max_ns"].as_u64().is_some_and(|x| x >= m)
                                    })
                                    && r["max_ns"].as_u64().is_some_and(|n| n > 0)
                            })
                    }),
            "resource inventory",
        )?;
    }
    ensure(
        crate::evidence::strict(&fs::read(dir.join("lifecycle.json"))?)? == lifecycle()?,
        "lifecycle receipt",
    )?;
    for (i, (file, note)) in LICENSED.into_iter().enumerate() {
        ensure(
            licensed[i]["file"] == file
                && licensed[i]["sha256"] == crate::evidence::digest(&dir.join(file))?
                && licensed[i]["accepted"].as_u64().is_some_and(|a| a > 0)
                && licensed[i]["median_hz"]
                    .as_f64()
                    .is_some_and(|h| (65.0..=1320.).contains(&h)),
            "licensed result",
        )?;
        ensure(
            crate::evidence::digest(&dir.join(file))?
                == crate::evidence::digest(
                    &Path::new("tools/validation/fixtures/acoustic").join(file),
                )?
                && dir.join(format!("{file}.tsv")).is_file(),
            "licensed diagnostic",
        )?;
        if note.is_some() {
            ensure(
                dir.join(format!("bowed-{file}")).is_file(),
                "missing audition",
            )?;
        }
    }
    Ok(())
}

fn source_band_controls() -> Result<()> {
    for (rate, stop, alias) in [
        (32000., 7560., 440.),
        (34300., 8135., 440.),
        (39999., 9559.75, 440.),
        (48000., 7560., 440.),
        (48000., 8110., 110.),
        (192000., 7560., 440.),
    ] {
        for peak in [0.03, 0.35] {
            for (outside, inside) in [(peak, 0.), (0., 0.003), (peak, 0.003)] {
                let mut lane = actual::Lane::prepare(rate).unwrap();
                let mut scored = 0;
                for i in 0..(rate * 0.25) as usize {
                    let t = TAU * i as f64 / rate;
                    let f = lane.push(
                        outside * (stop * t + 0.37).sin() + inside * (alias * t + 0.17).sin(),
                    );
                    if let Some(f) = f
                        && i as f64 >= rate * 0.1
                    {
                        scored += 1;
                        if inside == 0. {
                            ensure(
                                f.rejection == Some(actual::Rejection::UnsupportedBand)
                                    && f.hz.is_none()
                                    && f.quality == 0.
                                    && !f.start
                                    && !f.follow,
                                "stop-band alias",
                            )?;
                        } else {
                            ensure(
                                f.start
                                    && f.follow
                                    && f.hz.is_some_and(|v| (v / alias).log2().abs() * 1200. < 12.),
                                "paired in-band witness",
                            )?;
                        }
                    }
                }
                ensure(scored >= 29, "tone scoring aperture")?;
            }
        }
    }
    Ok(())
}
fn probes() -> Result<Value> {
    source_band_controls()?;
    let mut rows = Vec::new();
    for (a, b, expected) in [
        (196., 277.18, None),
        (196., 246.94, None),
        (220., 330., None),
        (1800., 0., None),
        (220., 440., Some(220.)),
        (110., 120., None),
    ] {
        let mut lane = actual::Lane::prepare(48000.).unwrap();
        let (mut accepted, mut ambiguities, mut rejected) = (0, 0, 0);
        for i in 0..48000 {
            let phase = TAU * i as f64 / 48000.;
            if let Some(f) = lane.push(0.18 * ((phase * a).sin() + (phase * b).sin()))
                && i >= 4800
            {
                if f.start {
                    accepted += 1;
                }
                if f.rejection == Some(actual::Rejection::Ambiguous) {
                    ambiguities += 1;
                }
                if f.hz.is_none() {
                    rejected += 1;
                }
                if let Some(h) = expected {
                    ensure(
                        f.start && f.hz.is_some_and(|v| (1200. * (v / h).log2()).abs() <= 25.),
                        "audible harmonic series",
                    )?;
                }
            }
        }
        if expected.is_none() && b != 120. {
            ensure(
                accepted == 0,
                "false double-stop or unsupported acquisition",
            )?;
        }
        rows.push(json!({"pair_hz":[a,b],"accepted":accepted,"ambiguous":ambiguities,"rejected":rejected,"close_unison_exploratory":b==120.}));
    }
    let mut boundary = 0;
    for edge in (40000..=192000).step_by(8000) {
        for rate in [(edge as f64).next_down(), edge as f64] {
            let mut lane = actual::Lane::prepare(rate).unwrap();
            let d = (rate / 8000.).floor();
            let hop = (0.005 * rate / d).round() * d;
            for i in 0..(0.1 * rate) as usize {
                let p = TAU * i as f64 * 440. / rate;
                let f = lane.push(0.05 * (p + 0.28).cos() + 0.3 * (3. * p + 0.1).sin());
                ensure(
                    f.is_some() == ((i + 1) % (hop as usize) == 0),
                    "fractional decimation edge",
                )?;
                if let Some(f) = f
                    && i as f64 > rate * 0.05
                {
                    ensure(
                        f.start && f.hz.is_some_and(|v| (v - 440.).abs() < 2.),
                        "fractional edge pitch",
                    )?;
                }
            }
            boundary += 1;
        }
    }
    let mut expressive = Vec::new();
    for duration in [0.06, 0.4] {
        let mut lane = actual::Lane::prepare(48000.).unwrap();
        let mut phase: f64 = 0.;
        let mut errors = Vec::new();
        let mut previous = None;
        let mut jumps = 0;
        let mut eligible = 0;
        let mut first = None;
        let mut confirmation = None;
        for i in 0..48000 {
            let t = i as f64 / 48000.;
            let cents = 400. * ((t - 0.25) / duration).clamp(0., 1.);
            let hz = 196. * 2f64.powf(cents / 1200.);
            let f = lane.push(0.12 * phase.sin() + 0.22 * (3. * phase + 0.2).cos());
            phase += TAU * hz / 48000.;
            if let Some(frame) = f {
                if frame.start
                    && let Some(v) = frame.hz
                {
                    first.get_or_insert(i);
                    if let Some(p) = previous {
                        let change: f64 = v / p;
                        if change.log2().abs() > 0.5 {
                            jumps += 1;
                        }
                        if change.log2().abs() * 1200. <= 65. {
                            confirmation.get_or_insert(i);
                        }
                    }
                    previous = Some(v);
                } else {
                    previous = None;
                }
                if (0.2..0.85).contains(&t) {
                    eligible += 1;
                    if let Some(v) = frame.hz.filter(|_| frame.follow) {
                        errors.push((1200. * (v / hz).log2()).abs());
                    }
                }
            }
        }
        ensure(
            errors.len() == eligible && jumps == 0 && confirmation.is_some(),
            "continuous slide coverage",
        )?;
        errors.sort_by(f64::total_cmp);
        expressive.push(json!({"duration_ms":duration*1000.,"eligible":eligible,"accepted":errors.len(),"first_ms":first.unwrap() as f64/48.,"pair_ms":confirmation.unwrap() as f64/48.,"emission_p95_cents":percentile(&errors,0.95),"gross_jumps":jumps}));
    }
    Ok(json!({"harmonic_and_unvoiced":rows,"decimator_edges":boundary,"slides":expressive}))
}
