//! Replay the private DSP source and compare with chronological direct sums.
use super::*;
use electrobow_dsp::i1_replay::pitch as actual;
mod diagnostics;
fn samples_at_quarters(z: &[f64]) -> Vec<[f64; 4]> {
    let mut out = vec![[0.; 4]; z.len()];
    for (i, v) in out.iter_mut().enumerate() {
        v[0] = z[i];
    }
    for phase in [1, 2, 3] {
        let kernel: Vec<_> = (-7..=8)
            .map(|k| {
                let x = f64::from(k) - phase as f64 / 4.;
                ((PI * x).sin() / (PI * x))
                    * (0.42 + 0.5 * (PI * x / 8.).cos() + 0.08 * (PI * x / 4.).cos())
            })
            .collect();
        let gain: f64 = kernel.iter().sum();
        for i in 8..z.len().saturating_sub(7) {
            out[i][phase] = kernel
                .iter()
                .enumerate()
                .map(|(j, h)| h * z[i + 7 - j])
                .sum::<f64>()
                / gain;
        }
    }
    out
}
fn minimum(y: &[f64]) -> (f64, f64) {
    let second = y[2] + y[0] - 2. * y[1];
    let dx = if second > 1e-12 {
        ((y[0] - y[2]) / (2. * second)).clamp(-0.5, 0.5)
    } else {
        0.
    };
    (dx, y[1] + 0.5 * dx * (y[2] - y[0] + dx * second))
}
fn reference(w: &Windows, quarters: &[[f64; 4]], end: usize, c: &[f64]) -> Option<(f64, f64)> {
    let host_end = (end + 1) * w.dec - 16 * w.dec;
    let source = w.conditioned[host_end - w.h * w.dec..host_end]
        .iter()
        .map(|x| x * x)
        .sum::<f64>()
        / (w.h * w.dec) as f64;
    let band = w.samples[end + 1 - w.h..=end]
        .iter()
        .map(|x| x * x)
        .sum::<f64>()
        / w.h as f64;
    if band < (1e-10_f64).max(1e-6 * source) {
        return None;
    }
    let mut candidates = Vec::new();
    for t in 2..w.k {
        if c[t] > c[t - 1] || c[t] >= c[t + 1] {
            continue;
        }
        let depth = minimum(&c[t - 1..=t + 1]).1.clamp(0., 1.);
        if t > 12 && depth > 0.26 {
            continue;
        }
        let scores: Vec<_> = (4 * t - 3..=4 * t + 3)
            .map(|lag| {
                let mut sums = [0.; 2];
                for i in (end + 9 - w.w..=end - 8).rev() {
                    let x = w.samples[i];
                    let y = quarters[i - lag / 4][lag % 4];
                    sums[0] += (x - y) * (x - y);
                    sums[1] += x * x + y * y;
                }
                sums[0] / sums[1].max(1e-12)
            })
            .collect();
        let j = (0..7)
            .min_by(|&a, &b| scores[a].total_cmp(&scores[b]))
            .unwrap();
        let (dx, e) = match j {
            0 | 6 => (0., scores[j]),
            _ => minimum(&scores[j - 1..=j + 1]),
        };
        let hz = 4. * w.fa / ((4 * t + j - 3) as f64 + dx);
        if hz > 1320. * 1.005 && e <= 0.001 {
            return None;
        }
        let depth = if e <= 0.001 { e.max(0.) } else { depth.max(e) };
        if (64.675..=1326.6).contains(&hz) && depth <= 0.26 {
            candidates.push((e.max(0.), hz.clamp(65., 1320.), depth.max(e)));
        }
    }
    let mut best = None;
    for entry in candidates {
        if best.is_none_or(|(e, _, _)| entry.0 + 0.001 < e) {
            best = Some(entry);
        }
    }
    let (error, hz, depth) = best?;
    let mut sum = [0.; 4];
    let aperture = (2. * w.w as f64 * hz / w.fa).floor() * w.fa / hz;
    for j in 0..=aperture.floor() as usize {
        let a = 0.5 * (1. - (TAU * j as f64 / aperture).cos());
        let x = w.samples[end - j];
        let phase = TAU * hz * j as f64 / w.fa;
        sum[0] += a * x * phase.cos();
        sum[1] += a * x * phase.sin();
        sum[2] += a * x * x;
        sum[3] += a;
    }
    let fraction = 2. * (sum[0].powi(2) + sum[1].powi(2)) / (sum[2] * sum[3]).max(1e-24);
    (fraction >= 0.0003 && error <= 0.075 && (error <= 0.025 || fraction >= 0.08))
        .then_some((hz, depth))
}
fn cases() -> csv::DeserializeRecordsIntoIter<&'static [u8], Case> {
    csv::ReaderBuilder::new()
        .delimiter(b'\t')
        .from_reader(include_bytes!("../../contracts/pitch.tsv").as_slice())
        .into_deserialize()
}
pub(crate) fn run(dir: &Path) -> Result<Value> {
    let mut rows = BufWriter::new(fs::File::create(dir.join("rows.jsonl"))?);
    let mut trace = BufWriter::new(fs::File::create(dir.join("di.tsv"))?);
    writeln!(
        trace,
        "file\tend\tfirst\thz\tquality\tfast\tstart\tfollow\trejection"
    )?;
    let mut maxima = [0.0f64; 4];
    let mut hops = 0u64;
    for record in cases() {
        let c = record?;
        let (signal, truth) = stimulus::generate(&c)?;
        let mut hash = Sha256::new();
        for x in &signal {
            hash.update(x.to_le_bytes());
        }
        ensure(
            format!("{:x}", hash.finalize()) == c.sha256,
            "Stage 10 stimulus hash",
        )?;
        let w = analysis(&signal, &c)?;
        let q = samples_at_quarters(&w.samples);
        let mut lane = actual::Lane::prepare(c.fs.into()).ok_or("rate")?;
        lane.reset(1, 0);
        let mut rank = Vec::new();

        for (tick, &x) in signal.iter().enumerate() {
            let frame = lane.push(x);
            ensure(
                frame.is_some() == ((tick + 1) % (w.h * w.dec) == 0),
                "hop clock",
            )?;
            let Some(f) = frame else { continue };
            if w.host.get(rank.len()) != Some(&tick) {
                continue;
            }
            ensure(
                f.valid
                    && f.end == tick as u64
                    && f.generation == 1
                    && f.first
                        == (tick + 1).saturating_sub((w.w + w.k - 1 + 32) * w.dec + 1) as u64,
                "support interval",
            )?;
            let i = rank.len();
            hops += 1;
            let d = &w.differences[i * (w.k + 1)..(i + 1) * (w.k + 1)];
            let mut normalized = vec![1.; d.len()];
            let mut sum = 0.;
            for k in 1..=w.k {
                sum += d[k];
                normalized[k] = if sum > 1e-12 {
                    k as f64 * d[k] / sum
                } else {
                    1.
                };
                maxima[0] = maxima[0].max((lane.differences()[k] - d[k]).abs());
                ensure(
                    (lane.differences()[k] - d[k]).abs() < 1e-8,
                    "direct difference",
                )?;
                // Near silence normalization amplifies binary64 recurrence drift.
                if sum > 1e-8 {
                    maxima[1] = maxima[1].max((lane.cmnd()[k] - normalized[k]).abs());
                    ensure(
                        (lane.cmnd()[k] - normalized[k]).abs() < 1e-5,
                        "direct normalization",
                    )?;
                }
            }
            let predicted = reference(&w, &q, (tick + 1) / w.dec - 1, &normalized);
            let quality = predicted.map_or(0., |(_, v)| 1. - v);
            maxima[2] = maxima[2].max(f.hz.zip(predicted).map_or(0., |(a, (b, _))| (a - b).abs()));
            maxima[3] = maxima[3].max((f.quality - quality).abs());
            ensure(
                f.hz.is_some() == predicted.is_some()
                    && f.hz
                        .zip(predicted)
                        .is_none_or(|(a, (b, _))| (a - b).abs() < 1e-6)
                    && (f.quality - quality).abs() < 1e-7
                    && f.start == predicted.is_some_and(|(_, d)| d < 0.15 && quality >= 0.85)
                    && f.follow == predicted.is_some(),
                &format!(
                    "direct selection {} {} {} {tick} {f:?} {predicted:?}",
                    c.group, c.fs, c.shape
                ),
            )?;
            let floor = match c.group.as_str() {
                "DI" => 0.004,
                "unpitched" => 0.,
                _ => 0.001,
            };
            ensure((f.fast >= floor) == w.above[i], "level eligibility")?;
            if c.group == "DI" {
                writeln!(
                    trace,
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:?}",
                    c.shape,
                    tick,
                    f.first,
                    f.hz.map(|x| x.to_string()).unwrap_or_default(),
                    f.quality,
                    f.fast,
                    f.start && w.above[i],
                    f.follow && w.above[i],
                    f.rejection
                )?;
            }
            let mut r = [0.; 9];
            if f.start {
                r[0] = f.hz.unwrap() / w.fa;
            }
            if f.follow {
                r[1] = f.hz.unwrap() / w.fa;
            }
            rank.push(r);
        }
        ensure(rank.len() == w.host.len(), "missing clock")?;
        for mode in 0..2 {
            let row = summarize(&c, &w, &rank, &truth, 0, mode, true)?;
            serde_json::to_writer(&mut rows, &row)?;
            writeln!(rows)?;
        }
    }
    rows.flush()?;
    trace.flush()?;
    crate::evidence::atomic(
        &dir.join("oracle.json"),
        &json!({"scored_hops":hops,"max_abs_d_cmnd_hz_quality":maxima}),
    )?;
    let path = dir.join("rows.jsonl");
    let original = fs::read(&path)?;
    let first_end = original
        .iter()
        .position(|&b| b == b'\n')
        .ok_or("first pitch row")?;
    let first = crate::evidence::strict(&original[..first_end])?;
    for (name, field, value) in [
        ("withdraw accepted", "accepted", json!(0)),
        ("invalid pitch", "median_hz", Value::Null),
        ("hide octave", "octave", Value::Null),
    ] {
        let mut broken = first.clone();
        broken[field] = value;
        let mut bytes = serde_json::to_vec(&broken)?;
        bytes.extend_from_slice(&original[first_end..]);
        ensure(grade_rows(bytes.as_slice()).is_err(), name)?;
    }
    ensure(
        grade_rows(&original[first_end + 1..]).is_err(),
        "omitted case negative",
    )?;
    diagnostics::run(dir)?;
    grade(dir)
}
fn grade_rows(reader: impl std::io::BufRead) -> Result<usize> {
    let mut rows = reader.lines();
    let mut failed = Vec::new();
    let mut count = 0;
    let mut inventory = Sha256::new();
    let mut first_ticks = Sha256::new();
    for record in cases() {
        let c = record?;
        for mode in ["start", "follow"] {
            let v = crate::evidence::strict(rows.next().ok_or("missing case")??.as_bytes())?;
            ensure(
                v["fs"] == c.fs
                    && v["sha256"] == c.sha256
                    && v["group"] == c.group
                    && v["f"] == c.f
                    && v["shape"] == c.shape
                    && v["peak"] == c.peak
                    && v["mode"] == mode
                    && v["method"] == "final-a2",
                "case identity",
            )?;
            let accepted = v["accepted"].as_u64().ok_or("accepted")?;
            let eligible = v["eligible"].as_u64().ok_or("eligible")?;
            ensure(
                accepted <= eligible && v["rejected"] == eligible - accepted,
                "coverage arithmetic",
            )?;
            let window = v["window"].as_u64().ok_or("window")?;
            let d = (c.fs / 8000) as usize;
            let fa = f64::from(c.fs) / d as f64;
            let w = (fa / 65.).ceil() as usize;
            let h = (0.005 * fa).round() as usize;
            let hop = h * d;
            let earliest = (c.score_from + 1).max((2 * w + 1) * d).div_ceil(hop) * hop - 1;
            let slots = c.score_until.saturating_sub(earliest).div_ceil(hop);
            ensure(
                v["decimation"] == d
                    && v["analysis_hz"] == fa
                    && v["H"] == h
                    && v["W"] == w
                    && v["K"] == w + 1
                    && v["score_from"] == c.score_from
                    && v["score_until"] == c.score_until
                    && v["stimulus_start"] == c.stimulus_start
                    && window == slots as u64
                    && eligible <= window,
                "registered pitch lattice",
            )?;
            let first = if accepted == 0 {
                ensure(
                    v["first_ms"].is_null() && v["median_hz"].is_null(),
                    "empty pitch observation",
                )?;
                0
            } else {
                let ms = v["first_ms"]
                    .as_f64()
                    .filter(|t| t.is_finite() && *t >= 0.)
                    .ok_or("first accepted time")?;
                let offset = (ms * f64::from(c.fs) / 1000.).round() as usize;
                let tick = offset
                    .checked_add(c.stimulus_start)
                    .ok_or("first sample overflow")?;
                ensure(
                    ms == offset as f64 * 1000. / f64::from(c.fs)
                        && tick >= earliest
                        && tick < c.score_until
                        && (tick + 1).is_multiple_of(hop)
                        && accepted <= (c.score_until - tick).div_ceil(hop) as u64,
                    "first accepted clock",
                )?;
                tick
            };
            if c.group != "DI" {
                first_ticks.update(format!("{} {mode} {first}\n", c.sha256));
            }
            inventory.update(format!("{} {mode} {window} {eligible}\n", c.sha256));
            if accepted > 0 {
                ensure(
                    v["median_hz"]
                        .as_f64()
                        .is_some_and(|f| (65.0..=1320.).contains(&f)),
                    "finite physical frequency",
                )?;
            }
            let pass = match c.group.as_str() {
                "unpitched" => accepted == 0,
                "DI" => accepted > 0,
                "trajectory" => {
                    accepted == eligible
                        && accepted > 0
                        && v["octave"] == 0
                        && v["lag_ms"].as_u64().is_some_and(|n| n <= 40)
                        && v["aligned_rms"]
                            .as_f64()
                            .is_some_and(|n| n <= if c.shape == "bend" { 15. } else { 12. })
                        && (c.shape == "bend"
                            || (v["modulation_hz"]
                                .as_f64()
                                .is_some_and(|x| (4.8..=5.2).contains(&x))
                                && v["depth_cents"]
                                    .as_f64()
                                    .is_some_and(|x| (25.0..=42.0).contains(&x))))
                }
                _ => {
                    accepted == eligible
                        && accepted > 0
                        && v["octave"]
                            .as_u64()
                            .is_some_and(|n| (n as f64) < 0.01 * eligible as f64)
                        && v["median"]
                            .as_f64()
                            .is_some_and(|x| (0.0..=12.).contains(&x))
                        && v["p95"].as_f64().is_some_and(|x| (0.0..=25.).contains(&x))
                }
            };
            if !pass {
                failed.push(v);
            }
            count += 1;
        }
    }
    ensure(
        format!("{:x}", inventory.finalize())
            == "11695afdc37e903d369fd1bd4efa79f41a81741174b6b9285b396a398ae27c0f",
        "frozen window and eligibility inventory",
    )?;
    ensure(
        format!("{:x}", first_ticks.finalize())
            == "43794dc9e7bc652822711634a1a21ea611e2d84df78722338659139125c8f4e3",
        "registered first labeled observations",
    )?;
    ensure(
        count == 13450 && rows.next().is_none(),
        "final result inventory",
    )?;
    ensure(
        failed.is_empty(),
        &format!("{} failed rows, first {:?}", failed.len(), failed.first()),
    )?;
    Ok(count)
}
pub(crate) fn grade(dir: &Path) -> Result<Value> {
    let count = grade_rows(BufReader::new(fs::File::open(dir.join("rows.jsonl"))?))?;
    check_di(dir)?;
    diagnostics::inspect(dir)?;
    Ok(json!({"rows":count,"fixtures":count/2,"failed_rows":0}))
}

// Rejoin recorded coverage to the actual time series when consuming evidence.
fn check_di(dir: &Path) -> Result<()> {
    use std::io::BufRead;
    let mut trace = csv::ReaderBuilder::new()
        .delimiter(b'\t')
        .from_path(dir.join("di.tsv"))?;
    let mut records = trace.records();
    let mut rows = BufReader::new(fs::File::open(dir.join("rows.jsonl"))?).lines();
    for case in cases() {
        let case = case?;
        let pair = [
            rows.next().ok_or("missing start row")??,
            rows.next().ok_or("missing follow row")??,
        ];
        if case.group != "DI" {
            continue;
        }
        let row = crate::evidence::strict(pair[0].as_bytes())?;
        let d = (case.fs / 8000) as usize;
        let fa = f64::from(case.fs) / d as f64;
        let hop = (0.005 * fa).round() as usize * d;
        let w = (fa / 65.).ceil() as usize;
        let mut counts = [0u64; 2];
        let mut first = [None, None];
        let mut windows = 0;
        for end in (hop - 1..case.score_until).step_by(hop) {
            if end + 1 < (2 * w + 1) * d || end < case.score_from {
                continue;
            }
            let r = records.next().ok_or("missing DI frame")??;
            ensure(
                r.len() == 9
                    && r[0] == case.shape
                    && r[1].parse::<usize>()? == end
                    && r[2].parse::<usize>()? == (end + 1).saturating_sub((2 * w + 32) * d + 1),
                "DI clock and support",
            )?;
            let q = r[4].parse::<f64>()?;
            let fast = r[5].parse::<f64>()?;
            ensure(
                fast.is_finite() && fast >= 0. && (0.0..=1.).contains(&q),
                "DI finite levels",
            )?;
            let start = r[6].parse::<bool>()?;
            let follow = r[7].parse::<bool>()?;
            if r[3].is_empty() {
                ensure(
                    q == 0.
                        && !start
                        && !follow
                        && matches!(
                            &r[8],
                            "Some(UnsupportedBand)"
                                | "Some(NoPeriod)"
                                | "Some(OutsideRange)"
                                | "Some(Ambiguous)"
                        ),
                    "DI withheld",
                )?;
            } else {
                ensure(
                    (65.0..=1320.).contains(&r[3].parse::<f64>()?)
                        && &r[8] == "None"
                        && follow == (fast >= 0.004 && q >= 0.74)
                        && (!start || follow && q >= 0.85),
                    "DI voiced",
                )?;
            }
            for (entry, on) in first.iter_mut().zip([start, follow]) {
                if on {
                    entry.get_or_insert(
                        (end - case.stimulus_start) as f64 * 1000. / f64::from(case.fs),
                    );
                }
            }
            counts[0] += u64::from(start);
            counts[1] += u64::from(follow);
            windows += 1;
        }
        for (bytes, time) in pair.iter().zip(first) {
            ensure(
                crate::evidence::strict(bytes.as_bytes())?["first_ms"].as_f64() == time,
                "first accepted DI sample",
            )?;
        }
        ensure(
            row["window"] == windows
                && row["accepted"] == counts[0]
                && crate::evidence::strict(pair[1].as_bytes())?["accepted"] == counts[1],
            "DI coverage join",
        )?;
    }
    ensure(records.next().is_none(), "extra DI frames")
}
