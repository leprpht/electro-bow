//! Actual live renderer and independent delivered-signal measurements.
pub mod acoustic;
pub mod review;
pub mod timing;
use crate::{Result, ensure, evidence, identity::resources, numerics};
use electrobow_dsp::{InstrumentControls, i1_replay::integrated_replay::Stream};
use serde_json::{Value, json};
use std::{f64::consts::TAU, path::Path};

pub const SETTINGS: InstrumentControls = InstrumentControls {
    attack_ms: 50.,
    character: 1.,
    noise: 0.5,
    saturation: 0.5,
    spectral_movement: 0.5,
    out: 0.5,
};
const CASES: [(&str, f64, f64); 17] = [
    ("low-soft", 82.41, 0.03),
    ("low-strong", 82.41, 0.35),
    ("mid", 196., 0.17),
    ("upper", 1318.51, 0.14),
    ("repick", 196., 0.16),
    ("legato", 196., 0.16),
    ("bend", 196., 0.16),
    ("slide", 196., 0.16),
    ("vibrato", 440., 0.12),
    ("mute-return", 110., 0.2),
    ("interruption", 196., 0.2),
    ("close-unison", 110., 0.15),
    ("chord", 196., 0.16),
    ("stop-band", 7560., 0.35),
    ("noise", 0., 0.1),
    ("hum", 60., 0.1),
    ("click", 0., 0.5),
];
fn stimulus(name: &str, hz: f64, amp: f64, i: usize, phase: &mut f64, rng: &mut u32) -> (f32, f64) {
    let t = i as f64 / 48000.;
    let f = match name {
        "legato" if t >= 0.5 => 293.66,
        "bend" => hz * (200. / 1200. * ((t - 0.3) / 0.2).clamp(0., 1.)).exp2(),
        "slide" => hz * (400. / 1200. * ((t - 0.3) / 0.06).clamp(0., 1.)).exp2(),
        "vibrato" => hz * (35. / 1200. * (TAU * 5. * t).sin()).exp2(),
        _ => hz,
    };
    let p = *phase;
    *phase += TAU * f / 48000.;
    *rng ^= *rng << 13;
    *rng ^= *rng >> 17;
    *rng ^= *rng << 5;
    let noise = 2. * f64::from(*rng) / f64::from(u32::MAX) - 1.;
    let signal = match name {
        "noise" => noise,
        "click" => f64::from(i == 12),
        "stop-band" | "hum" => (p + 0.37).sin(),
        "chord" => 0.5 * (p.sin() + (TAU * 277.18 * t).sin()),
        "close-unison" => 0.5 * (p.sin() + (TAU * 120. * t).sin()),
        "interruption" if (0.45..0.48).contains(&t) => noise,
        "mute-return" if (0.40..0.72).contains(&t) => 0.,
        _ => {
            (0.65 * p.sin() + 0.25 * (2. * p + 0.2).sin() + 0.1 * (3. * p + 0.45).sin())
                * if name == "repick" {
                    if t < 0.5 {
                        (-7. * t).exp()
                    } else {
                        (-3. * (t - 0.5)).exp()
                    }
                } else {
                    1.
                }
        }
    };
    (if t < 1.2 { (amp * signal) as f32 } else { 0. }, f)
}
fn rms(x: &[f64]) -> f64 {
    (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt()
}
fn fundamental(x: &[f64]) -> f64 {
    let n = x.len();
    let window = numerics::hann(n);
    let mut signal = vec![0.; 8 * n];
    for ((y, v), w) in signal.iter_mut().zip(x).zip(window) {
        *y = v * w;
    }
    let spec = numerics::spectrum(&signal);
    let k = (1..=signal.len() / 2)
        .max_by(|&a, &b| spec[a].norm_sqr().total_cmp(&spec[b].norm_sqr()))
        .unwrap();
    let offset = if k + 1 < spec.len() {
        let [a, b, c] = [k - 1, k, k + 1].map(|j| spec[j].norm().max(1e-100).ln());
        if (a - 2. * b + c).abs() > 1e-12 {
            ((a - c) / (2. * (a - 2. * b + c))).clamp(-0.5, 0.5)
        } else {
            0.
        }
    } else {
        0.
    };
    (k as f64 + offset) * 48000. / signal.len() as f64
}
// Estimate delivered pitch independently of the production period selector.
// The Hann window is centered at each reported sample; lag is scored separately.
fn trajectory(samples: &[f64], truth: &[f64]) -> Value {
    let points: Vec<_> = (9600..48000)
        .step_by(480)
        .map(|i| (i, fundamental(&samples[i - 1024..i + 1024])))
        .collect();
    let score = |lag: usize| {
        (points
            .iter()
            .map(|&(i, f)| (1200. * (f / truth[i - lag * 48]).log2()).powi(2))
            .sum::<f64>()
            / points.len() as f64)
            .sqrt()
    };
    let best = (0..=45)
        .min_by(|&a, &b| score(a).total_cmp(&score(b)))
        .unwrap();
    let gross = points
        .iter()
        .filter(|&&(i, f)| (1200. * (f / truth[i]).log2()).abs() >= 600.)
        .count();
    json!({"hops":points.len(),"rms_cents":score(0),"lag_ms":best,"aligned_rms_cents":score(best),"gross":gross})
}
fn recorded_low_e() -> Result<Value> {
    let path = Path::new("ThirdParty/q/test/audio_files/1a-Low-E.wav");
    let (fs, data) = crate::recordings::read(path)?;
    let mut stream = Stream::new(f64::from(fs), 1).unwrap();
    let mut launches = Vec::new();
    let mut last = None;
    for (i, &x) in data.iter().take(2 * fs as usize).enumerate() {
        stream.process(&mut [x as f32], &mut [0.], SETTINGS);
        let owner = stream.observe(0).owner;
        if owner != last && owner.is_some() {
            launches.push(i);
        }
        last = owner;
    }
    Ok(
        json!({"source":path,"source_hash":crate::evidence::digest(path)?,"rate":fs,"first_two_seconds_launches":launches}),
    )
}
fn musical(dir: &Path) -> Result<Value> {
    let mut rows = Vec::new();
    for (name, hz, amp) in CASES {
        let mut stream = Stream::new(48000., 1).unwrap();
        let (mut phase, mut rng) = (0., 739);
        let mut samples = Vec::new();
        let mut truth = Vec::new();
        let mut mix_peak = 0.0_f64;
        let mut limiter = 0;
        let mut launches = Vec::new();
        let mut disposals = Vec::new();
        let mut attack = vec![None; 3];
        let mut last = None;
        let mut feature = 0usize;
        let mut color = 0usize;
        let mut gain = 0.0_f64;
        let mut peak = 0.0_f64;
        let mut pre_peak = 0.0_f64;
        let mut protected = 0;
        let mut delta = 0.0_f64;
        let mut previous = 0.;
        let mut orbit = Vec::new();
        for i in 0..120000 {
            let (x, target) = stimulus(name, hz, amp, i, &mut phase, &mut rng);
            truth.push(target);
            let (mut l, mut r) = ([x], [-x]);
            stream.process(&mut l, &mut r, SETTINGS);
            let v = f64::from(l[0]);
            ensure(
                v.is_finite() && r[0].is_finite() && v.abs() <= 0.980001,
                "finite protected pair",
            )?;
            let o = stream.observe(0);
            let (mix, linked_gain) = stream.protection();
            mix_peak = mix_peak.max(mix);
            limiter += usize::from(linked_gain < 1. - 1e-8);
            if o.owner != last {
                if o.owner.is_some() {
                    launches.push(i);
                }
                if last.is_some() {
                    disposals.push(i);
                }
                last = o.owner;
            }
            for (first, threshold) in attack.iter_mut().zip([0., 0.1, 0.9]) {
                if o.cache[0] > threshold && o.cache[1] != 0. {
                    first.get_or_insert(i);
                }
            }
            color += usize::from(o.permission > 0. && o.has_feature);
            feature += usize::from(o.has_feature);
            gain = gain.max(o.cache[0]);
            peak = peak.max(v.abs());
            delta = delta.max((v - previous).abs());
            previous = v;
            pre_peak = pre_peak.max(o.cache[1].abs());
            protected += usize::from(v.abs() >= 0.979999);
            if (33600..52800).contains(&i) {
                orbit.push(o.m5);
            }
            samples.push(v);
        }
        let measured = fundamental(&samples[33600..52800]);
        let freq = match name {
            "legato" => 293.66,
            "bend" => hz * 2f64.powf(200. / 1200.),
            "slide" => hz * 2f64.powf(400. / 1200.),
            _ => hz,
        };
        let cents = if freq > 0. {
            Some(1200. * (measured / freq).log2())
        } else {
            None
        };
        let o = stream.observe(0);
        let motion =
            matches!(name, "bend" | "slide" | "vibrato").then(|| trajectory(&samples, &truth));
        rows.push(json!({"pre_protection_peak":mix_peak,"limiter_samples":limiter,"trajectory":motion,"case":name,"launch_ticks":launches,"dispose_ticks":disposals,"wet_onset_10_90_ticks":attack,"peak":peak,"max_sample_step":delta,
            "sustain_rms":rms(&samples[33600..52800]),"m5_rms":rms(&orbit),"strongest_hz":measured,"stationary_offset_cents":cents,
            "max_wet_envelope":gain,"wet_product_peak":pre_peak,"ceiling_samples":protected,"feature_samples":feature,"colored_samples":color,
            "faults":o.faults,"terminal_idle":o.owner.is_none(),"tail_peak":samples[110400..].iter().map(|x|x.abs()).fold(0.,f64::max)}));
    }
    evidence::atomic(&dir.join("musical.json"), &json!(rows))?;
    Ok(json!(rows))
}
fn memory(dir: &Path) -> Result<Value> {
    let mut rates = vec![32000., 44100., 48000., 96000., 192000.];
    for n in (40000..=192000).step_by(8000) {
        rates.push(f64::from(n).next_down());
    }
    let mut rows = Vec::new();
    for fs in rates {
        let (s, alloc) = resources::measure(|| Stream::new(fs, 8192).unwrap());
        let [inline, histories, rings, bands, source] = s.storage();
        let host = 2 * 8192 * 4;
        let analysis = inline + histories;
        let total = analysis + rings + bands + source + host;
        ensure(
            alloc[3] + size_of::<Stream>() == total - host,
            "integrated allocation inventory",
        )?;
        rows.push(json!({"fs":fs,"capacity":8192,"inline":inline,"analysis_heap":histories,"analysis":analysis,"physical_rings":rings,
            "bands":bands,"source":source,"juce_wet_payload":host,"total":total,"rust_requested":alloc[3],"rust_allocator_usable":alloc[4]}));
    }
    let mut s = Stream::new(48000., 257).unwrap();
    let mut worst = 0.;
    let mut faults = 0;
    let mut valid = true;
    let mut work = || {
        let mut pos = 0;
        let mut tested = false;
        while pos < 96000 {
            let n = (96000 - pos).min(257);
            let mut l = [0.; 257];
            let mut r = [0.; 257];
            for j in 0..n {
                l[j] = if pos + j < 72000 {
                    (0.2 * (TAU * 196. * (pos + j) as f64 / 48000.).sin()) as f32
                } else {
                    f32::from_bits(1)
                };
                r[j] = -l[j];
            }
            if !tested && pos >= 24000 {
                s.inject_fault();
                tested = true;
            }
            s.process(&mut l[..n], &mut r[..n], SETTINGS);
            valid &= l[..n]
                .iter()
                .chain(&r[..n])
                .all(|v| v.is_finite() && v.abs() <= 0.980001);
            worst = f32::max(worst, l[0].abs());
            pos += n;
        }
        faults = s.observe(0).faults;
        valid &= s.observe(1).faults == 0;
        s.process(&mut [], &mut [], SETTINGS);
        s.reset();
    };
    let (_, ops) = resources::measure(&mut work);
    #[cfg(unix)]
    let stack = resources::stack::watermark(work)?;
    #[cfg(not(unix))]
    let stack: Option<usize> = None;
    ensure(
        valid && worst > 0. && faults > 0 && ops[..3] == [0; 3],
        "integrated fault/heap exercise",
    )?;
    let v = json!({"rates":rows,"live_ops":&ops[..3],"stack":stack,"injected_faults":faults});
    evidence::atomic(&dir.join("memory.json"), &v)?;
    Ok(v)
}
pub fn run(dir: &Path) -> Result<Value> {
    let memory = memory(dir)?;
    let musical = musical(dir)?;
    Ok(json!({"memory":memory,"musical":musical,"recorded_low_e":recorded_low_e()?}))
}
pub fn grade(dir: &Path, v: &Value) -> Result<()> {
    for key in ["musical", "memory"] {
        let saved: Value =
            serde_json::from_slice(&std::fs::read(dir.join(format!("{key}.json")))?)?;
        ensure(saved == v[key], "integrated measurement join")?;
    }
    let reference = &v["recorded_low_e"];
    ensure(
        reference["rate"] == 44100
            && reference["source_hash"]
                == "100c059da02e2c3be673ed756f0f05858afc698765e7402d4ec9faae41e0c832"
            && reference["first_two_seconds_launches"] == json!([58299]),
        "recorded Low E launch",
    )?;
    let mut rates = vec![32000., 44100., 48000., 96000., 192000.];
    rates.extend(
        (40000..=192000)
            .step_by(8000)
            .map(|n| f64::from(n).next_down()),
    );
    let rows = v["memory"]["rates"].as_array().ok_or("memory rates")?;
    ensure(rows.len() == rates.len(), "rate inventory")?;
    for (r, fs) in rows.iter().zip(rates) {
        let bytes = |k: &str| r[k].as_u64().ok_or("prepared allocation field");
        let a = bytes("analysis")?;
        ensure(
            r["fs"] == fs
                && r["capacity"] == 8192
                && a == bytes("inline")? + bytes("analysis_heap")?
                && bytes("physical_rings")? == 4 * ((fs / 65.).ceil() as u64 + 4) * 8
                && bytes("total")? == a + bytes("physical_rings")? + 262144 + 196608 + 65536
                && r["bands"] == 262144
                && r["source"] == 196608
                && r["juce_wet_payload"] == 65536
                && bytes("rust_allocator_usable")? >= bytes("rust_requested")?,
            "prepared allocation accounting",
        )?;
    }
    let m = &v["memory"];
    ensure(
        m["live_ops"] == json!([0, 0, 0])
            && m["rates"].as_array().is_some_and(|a| {
                a.len() == 25
                    && a.iter().all(|r| {
                        r["analysis"].as_u64().is_some_and(|v| v <= 65536)
                            && r["total"].as_u64().is_some_and(|v| v <= 838860)
                    })
            }),
        "integrated memory ceiling",
    )?;
    let a = v["musical"].as_array().ok_or("musical evidence")?;
    ensure(a.len() == CASES.len(), "musical inventory")?;
    for (r, (name, _, _)) in a.iter().zip(CASES) {
        ensure(
            r["case"] == name
                && r["faults"] == 0
                && r["terminal_idle"] == true
                && r["tail_peak"] == 0.,
            "finite retirement",
        )?;
        if matches!(name, "bend" | "slide" | "vibrato") {
            ensure(
                r["trajectory"]["hops"] == 80
                    && r["trajectory"]["gross"] == 0
                    && r["trajectory"]["aligned_rms_cents"]
                        .as_f64()
                        .is_some_and(|v| v < 25.),
                "delivered expressive pitch",
            )?;
        }
        let launches = r["launch_ticks"].as_array().ok_or("real launches")?.len();
        match name {
            "hum" | "noise" | "click" | "stop-band" | "chord" => {
                ensure(launches == 0, "unsupported input launched")?
            }
            "close-unison" => {}
            "repick" | "legato" | "mute-return" => ensure(launches >= 2, "missing replacement")?,
            _ => ensure(launches == 1, "unexpected acquisition count")?,
        }
        if matches!(
            name,
            "low-soft" | "low-strong" | "mid" | "upper" | "legato" | "bend" | "slide" | "repick"
        ) {
            ensure(
                r["stationary_offset_cents"]
                    .as_f64()
                    .is_some_and(|v| v.abs() < 25.)
                    && r["sustain_rms"].as_f64().is_some_and(|v| v > 0.001),
                &format!("delivered pitch/sustain {name}"),
            )?;
        }
    }
    Ok(())
}
