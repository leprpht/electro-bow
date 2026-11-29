//! Actual live renderer and independent delivered-signal measurements.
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
    k as f64 * 48000. / signal.len() as f64
}
fn musical(dir: &Path) -> Result<Value> {
    let mut rows = Vec::new();
    for (name, hz, amp) in CASES {
        let mut stream = Stream::new(48000., 1).unwrap();
        let (mut phase, mut rng) = (0., 739);
        let mut samples = Vec::new();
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
            let (x, _) = stimulus(name, hz, amp, i, &mut phase, &mut rng);
            let (mut l, mut r) = ([x], [-x]);
            stream.process(&mut l, &mut r, SETTINGS);
            let v = f64::from(l[0]);
            ensure(
                v.is_finite() && r[0].is_finite() && v.abs() <= 0.980001,
                "finite protected pair",
            )?;
            let o = stream.observe(0);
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
        rows.push(json!({"case":name,"launch_ticks":launches,"dispose_ticks":disposals,"wet_onset_10_90_ticks":attack,"peak":peak,"max_sample_step":delta,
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
    Ok(json!({"memory":memory,"musical":musical}))
}
pub fn grade(v: &Value) -> Result<()> {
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
