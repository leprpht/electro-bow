//! Live V14/V17 and lane retirement checks at the emitting sample.
use super::*;
use crate::identity::stationary::{Spectrum, near};
use electrobow_dsp::i1_replay::pitch::Lane as Pitch;

fn hold() -> Result<Value> {
    let fs = 48000.;
    let mut stream = Stream::new(fs, 1).unwrap();
    let mut pitch = Pitch::prepare(fs).unwrap();
    let mut last_support = 0;
    let mut release = None;
    let mut dispose = None;
    let mut prev = 0.;
    let mut wet = Vec::new();
    for i in 0..144000 {
        let t = i as f64 / fs;
        let x = if t < 1.4 {
            (0.35 * (-t / 0.16).exp() * (TAU * 110. * t).sin()) as f32
        } else {
            0.
        };
        if let Some(f) = pitch.push(f64::from(x))
            && f.follow
            && f.fast >= 0.001
        {
            last_support = i;
        }
        let mut l = [x];
        stream.process(&mut l, &mut [0.], SETTINGS);
        let o = stream.observe(0);
        wet.push(o.cache[1]);
        if o.cache[0] < prev && release.is_none() {
            release = Some(i);
        }
        if o.cache[0] == 0. && prev > 0. {
            dispose = Some(i);
        }
        prev = o.cache[0];
    }
    let begin = release.ok_or("natural release")?;
    let end = dispose.ok_or("hold disposal")?;
    let level = rms(&wet[last_support..last_support + 19200]);

    Ok(
        json!({"last_support":last_support,"release":begin,"dispose":end,"first_400ms_held_wet_rms":level}),
    )
}
fn faults() -> Result<Value> {
    let mut rows = Vec::new();
    for fs in [32000., 44100., 44150., 48000., 192000.] {
        let mut stream = Stream::new(fs, 1).unwrap();
        let mut peer = Stream::new(fs, 1).unwrap();
        let mut direct = Stream::new(fs, 1).unwrap();
        let detect = (0.25 * fs) as usize;
        let n = (0.005 * fs).round() as usize;
        let mut committed = 0;
        let mut saved = [0.; 2];
        let mut old = None;
        let mut after = None;
        for i in 0..(0.5 * fs) as usize {
            let x = (0.045 * (TAU * 196. * i as f64 / fs).sin()) as f32;
            if i == detect {
                let o = stream.observe(0);
                saved = o.cache;
                old = o.owner;
                committed = o.commits;
                stream.inject_fault();
            }
            let (mut l, mut r) = ([x], [-x]);
            let (mut a, mut b) = (l, r);
            stream.process(&mut l, &mut r, SETTINGS);
            peer.process(&mut a, &mut b, SETTINGS);
            let mut dry = [x];
            direct.process(
                &mut dry,
                &mut [-x],
                InstrumentControls {
                    character: 0.,
                    ..SETTINGS
                },
            );
            ensure(r == b, "live fault peer lane")?;
            let o = stream.observe(0);
            if (detect..detect + n).contains(&i) {
                let scale = (n - 1 - (i - detect)) as f64 / n as f64;
                // Character=Out-unity, direct still contributes while the cached E decays.
                let expected = saved.map(|v| scale * v);
                let reconstructed = (1. - expected[0]) * f64::from(dry[0]) + expected[1];
                ensure(
                    o.owner.is_none()
                        && o.faults == 1
                        && o.commits == committed + 1
                        && (f64::from(l[0]) - reconstructed).abs() <= 2e-7,
                    "actual cached product fade",
                )?;
            } else if i >= detect + n && o.owner.is_some() {
                after = o.owner;
            }
        }
        let first = old.ok_or("fault witness was inactive")?;
        let next = after.ok_or("fresh reacquisition")?;
        ensure(
            next.0 > first.0 && stream.observe(0).faults == 1 && stream.observe(1).faults == 0,
            "fault serial/peer",
        )?;
        stream.reset();
        for i in 0..(0.15 * fs) as usize {
            let x = (0.045 * (TAU * 196. * i as f64 / fs).sin()) as f32;
            stream.process(&mut [x], &mut [-x], SETTINGS);
        }
        let reset = stream.observe(0);
        ensure(
            reset.generation == 1 && reset.owner.is_some_and(|o| o.0 > next.0),
            "generation and prepared serial",
        )?;
        rows.push(json!({"rate":fs,"detect":detect,"fade":n,"retired":first,"reacquired":next,"after_reset":reset.owner}));
    }
    Ok(json!(rows))
}

fn cases() -> Vec<(u32, f64, f64, f64)> {
    let mut cases = Vec::new();
    for f in [82.41, 196., 440.] {
        for sat in [0., 0.5, 1.] {
            for mov in [0., 1.] {
                cases.push((48000u32, f, sat, mov));
            }
        }
    }
    for fs in [32000, 44100, 48000, 88200, 96000, 176400, 192000] {
        cases.push((fs, 1318.51, 0.5, 0.5));
    }
    cases
}
fn stationary() -> Result<Value> {
    let mut rows = Vec::new();
    for (fs, hz, saturation, movement) in cases() {
        let mut off = Vec::new();
        let mut same_m5 = Vec::new();
        let mut off_owner = None;
        for depth in [0., 0.5, 1.] {
            let mut stream = Stream::new(f64::from(fs), 1).unwrap();
            let mut wet = Vec::new();
            let mut m5 = Vec::new();
            let mut q = Vec::new();
            let mut epoch = None;
            let ctrl = InstrumentControls {
                noise: depth,
                saturation,
                spectral_movement: movement,
                ..SETTINGS
            };
            for i in 0..3 * fs {
                let a = TAU * hz * f64::from(i) / f64::from(fs);
                let x = (0.1 * (a.sin() + 0.45 * (2. * a + 0.2).sin() + 0.3 * (3. * a + 0.3).sin()))
                    as f32;
                stream.process(&mut [x], &mut [0.], ctrl);
                if i >= 2 * fs {
                    let o = stream.observe(0);
                    let (normalized, neutral) = stream.carrier(0);
                    if i == 2 * fs {
                        epoch = o.owner;
                    }
                    ensure(
                        o.owner.is_some() && o.owner == epoch && o.cache[0] == 1. && o.faults == 0,
                        "steady voice epoch",
                    )?;
                    wet.push(normalized);
                    m5.push(o.m5);
                    q.push(neutral);
                }
            }
            let s = Spectrum::new(&wet, fs);
            let anchor = Spectrum::new(&m5, fs).peak;
            let eta = anchor.map(|f| {
                s.band_metrics(fs, f, f64::from(fs) / 2.)["eta"]
                    .as_f64()
                    .unwrap_or(0.)
            });
            let level = 20. * (rms(&wet) / rms(&m5)).log10();
            let color = 20. * (rms(&wet) / rms(&q)).log10();
            if depth == 0. {
                off = wet.clone();
                same_m5 = m5.clone();
                off_owner = epoch;
            }
            ensure(
                same_m5 == m5 && epoch == off_owner,
                "pair original guide, controls and tick order",
            )?;
            let diff = wet
                .iter()
                .zip(&off)
                .map(|(a, b)| (a - b).powi(2))
                .sum::<f64>();
            let residual = 20.
                * ((diff / f64::from(fs)).sqrt() / rms(&off))
                    .max(1e-12)
                    .log10();
            rows.push(json!({"rate":fs,"hz":hz,"saturation":saturation,"movement":movement,"noise":depth,"epoch":epoch,"m5_hz":anchor,"peak_hz":s.peak,"eta":eta,"m5_ratio_db":level,"q_ratio_db":color,"paired_residual_db":residual,"wet_rms":rms(&wet),
                "pass":near(anchor,hz)&&near(s.peak,hz)&&level.abs()<=3.&&color.abs()<=3. && (depth!=0.5 || residual<= -28.) && (!(depth==0.5 || fs==32000 && depth==0.) || eta.is_some_and(|e|e>=0.85))}));
        }
    }
    Ok(json!(rows))
}
pub fn run(dir: &Path) -> Result<Value> {
    let rows = stationary()?;
    evidence::atomic(&dir.join("v17.json"), &rows)?;
    let held = hold()?;
    evidence::atomic(&dir.join("hold.json"), &held)?;
    let retired = faults()?;
    evidence::atomic(&dir.join("faults.json"), &retired)?;
    Ok(json!({"hold":held,"faults":retired,"stationary":rows}))
}
pub fn grade(dir: &Path, v: &Value) -> Result<()> {
    for (file, key) in [
        ("v17", "stationary"),
        ("hold", "hold"),
        ("faults", "faults"),
    ] {
        let recorded: Value =
            serde_json::from_slice(&std::fs::read(dir.join(format!("{file}.json")))?)?;
        ensure(recorded == v[key], "acoustic measurement join")?;
    }
    let rows = v["stationary"].as_array().ok_or("V17 matrix")?;
    let expected: Vec<_> = cases()
        .into_iter()
        .flat_map(|c| [0., 0.5, 1.].map(|d| (c, d)))
        .collect();
    ensure(rows.len() == expected.len(), "V17 matrix size")?;
    let mut passing = true;
    let mut ranges = [(f64::INFINITY, 0f64); 3];
    for (r, ((rate, hz, sat, mov), noise)) in rows.iter().zip(expected) {
        ensure(
            r["rate"] == rate
                && r["hz"] == hz
                && r["saturation"] == sat
                && r["movement"] == mov
                && r["noise"] == noise,
            "V17 case identity",
        )?;
        let ok = near(r["m5_hz"].as_f64(), hz)
            && near(r["peak_hz"].as_f64(), hz)
            && ["m5_ratio_db", "q_ratio_db"]
                .iter()
                .all(|k| r[k].as_f64().is_some_and(|x| x.abs() <= 3.))
            && (noise != 0.5 || r["paired_residual_db"].as_f64().is_some_and(|v| v <= -28.))
            && (!(noise == 0.5 || rate == 32000 && noise == 0.)
                || r["eta"].as_f64().is_some_and(|v| v >= 0.85));
        ensure(r["pass"] == ok, "V17 measured disposition")?;
        passing &= ok;
        if hz == 1318.51 {
            let rms = r["wet_rms"]
                .as_f64()
                .filter(|v| *v > 0.)
                .ok_or("V20 wet RMS")?;
            let (lo, hi) = &mut ranges[(2. * noise) as usize];
            *lo = lo.min(rms);
            *hi = hi.max(rms);
        }
    }
    let h = &v["hold"];
    let last = h["last_support"].as_u64().ok_or("natural support tick")?;
    ensure(
        h["release"] == last + 36000
            && h["dispose"] == last + 40799
            && h["first_400ms_held_wet_rms"]
                .as_f64()
                .is_some_and(|v| v > 10f64.powf(-48. / 20.)),
        "integrated hold duration or level",
    )?;
    let rows = v["faults"].as_array().ok_or("fault inventory")?;
    ensure(rows.len() == 5, "fault rate count")?;
    for (r, fs) in rows.iter().zip([32000f64, 44100., 44150., 48000., 192000.]) {
        let id = |k: &str| r[k][0].as_u64().ok_or("serial");
        ensure(
            r["rate"] == fs
                && r["detect"] == (0.25 * fs) as usize
                && r["fade"] == (0.005 * fs).round() as usize
                && id("retired")? < id("reacquired")?
                && id("reacquired")? < id("after_reset")?,
            "retirement disposition",
        )?;
    }
    ensure(
        passing,
        "integrated V17 level, pitch, harmonic or paired residual",
    )?;
    ensure(
        ranges
            .into_iter()
            .all(|(lo, hi)| 20. * (hi / lo).log10() < 3.),
        "integrated high-note V20 spread",
    )
}
