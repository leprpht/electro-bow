//! Read the final component and integrated records together, including measured failures.
use super::{SETTINGS, Stream};
use crate::{Result, ensure, evidence, publication, recordings};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path};

const SUITES: [&str; 9] = [
    "pitch-final",
    "i1-production-controls",
    "i1-production-numerics",
    "integrated-engine",
    "integrated-acoustic",
    "integrated-package",
    "integrated-audition",
    "integrated-stress",
    "integrated-performance",
];

fn stereo_and_automation() -> Result<Value> {
    use crate::identity::stationary::{Spectrum, near};
    const FS: u32 = 48000;
    let mut rows = Vec::new();
    for name in ["left", "duplicate", "inverted", "independent"] {
        let mut stream = Stream::new(f64::from(FS), 1).unwrap();
        let mut wet: [Vec<f64>; 2] = Default::default();
        let mut symmetry = 0f64;
        for i in 0..2 * FS {
            let phase = std::f64::consts::TAU * f64::from(i) / f64::from(FS);
            let x = (0.12 * (110. * phase).sin()) as f32;
            let y = match name {
                "left" => 0.,
                "duplicate" => x,
                "inverted" => -x,
                _ => (0.12 * (196. * phase).sin()) as f32,
            };
            let (mut l, mut r) = ([x], [y]);
            stream.process(&mut l, &mut r, SETTINGS);
            let err = match name {
                "left" => r[0],
                "duplicate" => l[0] - r[0],
                "inverted" => l[0] + r[0],
                _ => 0.,
            };
            symmetry = symmetry.max(f64::from(err.abs()));
            if i >= FS {
                wet[0].push(f64::from(l[0]));
                wet[1].push(f64::from(r[0]));
            }
        }
        let peaks = wet.each_ref().map(|v| Spectrum::new(v, FS).peak);
        ensure(
            near(peaks[0], 110.)
                && if name == "left" {
                    peaks[1].is_none() && symmetry == 0.
                } else {
                    near(peaks[1], if name == "independent" { 196. } else { 110. })
                        && symmetry < 1e-6
                },
            "stereo delivered pitch and symmetry",
        )?;
        rows.push(json!({"case":name,"delivered_hz":peaks,"symmetry_error":symmetry}));
    }
    let mut a = Stream::new(f64::from(FS), 1).unwrap();
    let mut b = Stream::new(f64::from(FS), 1).unwrap();
    let mut max = 0f64;
    for i in 0..2 * FS {
        let v = (0.2 * (std::f64::consts::TAU * 196. * f64::from(i) / f64::from(FS)).sin()) as f32;
        let (mut x, mut y) = ([v], [v]);
        let settings = |t| {
            if i < t {
                SETTINGS
            } else {
                electrobow_dsp::InstrumentControls {
                    character: 0.15,
                    noise: 1.,
                    saturation: 0.,
                    spectral_movement: 1.,
                    attack_ms: 200.,
                    ..SETTINGS
                }
            }
        };
        a.process(&mut x, &mut [0.], settings(FS));
        b.process(&mut y, &mut [0.], settings(FS + 1));
        ensure(x[0].is_finite() && y[0].is_finite(), "automated delivery")?;
        max = max.max(f64::from((x[0] - y[0]).abs()));
    }
    ensure(max < 0.01, "one-sample shifted automation discontinuity")?;
    Ok(json!({"stereo":rows,"one_sample_shifted_automation_max_fs":max}))
}

pub fn inspect(root: &Path) -> Result<Value> {
    let product_inputs = publication::runtime_inputs()?;
    let mut records = BTreeMap::new();
    let mut archived = None;
    let mut passed = true;
    let mut levels = Vec::new();
    let image = evidence::digest(Path::new(
        "build/1.7.0/extracted/ElectroBow.vst3/Contents/MacOS/ElectroBow",
    ))?;
    for suite in SUITES {
        let location = root.join(suite);
        let receipt = publication::inspect(&location, suite)?;
        let success = receipt["status"] == "passed";
        ensure(
            success
                || receipt["status"] == "failed"
                    && receipt["error"] == "packaged callback timing gate"
                    && matches!(suite, "integrated-performance" | "integrated-stress"),
            "requires a complete authenticated measurement for every suite",
        )?;
        passed &= success;
        let run = location.join(receipt["run_id"].as_str().ok_or("child run id")?);
        let provenance = evidence::strict(&fs::read(run.join("provenance.json"))?)?;
        ensure(
            provenance["inputs"] == json!(product_inputs),
            "candidate product inputs changed",
        )?;
        let identity = json!([
            receipt["revision"],
            receipt["executable_sha256"],
            provenance["source_sha256"]
        ]);
        ensure(
            archived.get_or_insert_with(|| identity.clone()) == &identity,
            "candidate suite revision/build mismatch",
        )?;
        let binary = match suite {
            "integrated-performance" | "integrated-stress" => Some(
                evidence::strict(&fs::read(run.join("timing-environment.json"))?)?["image"].clone(),
            ),
            "integrated-package" => Some(
                evidence::strict(&fs::read(run.join("evidence.json"))?)?["results"]["binary"]
                    .clone(),
            ),
            "integrated-audition" => {
                let manifest = evidence::strict(&fs::read(run.join("manifest.json"))?)?;
                for excerpt in manifest["excerpts"].as_array().ok_or("audition excerpts")? {
                    let name = excerpt["excerpt"].as_str().ok_or("excerpt name")?;
                    let (rate, di) = recordings::read(&run.join(format!("{name}-DI.wav")))?;
                    let (wet_rate, wet) = recordings::read(&run.join(format!("{name}-1.7.0.wav")))?;
                    ensure(
                        wet_rate == rate && wet.len() == di.len(),
                        "paired audition length",
                    )?;
                    let mut stream =
                        Stream::new(f64::from(rate), 1).ok_or("audition preparation")?;
                    let mut before = 0f64;
                    let mut after = 0f64;
                    let mut min_gain = 1f64;
                    let mut reduced = 0u64;
                    let mut max_error = 0f64;
                    for (&x, &y) in di.iter().zip(&wet) {
                        let mut left = [x as f32];
                        stream.process(&mut left, &mut [0.], SETTINGS);
                        let (peak, gain) = stream.protection();
                        before = before.max(peak);
                        after = after.max(y.abs());
                        min_gain = min_gain.min(gain);
                        reduced += u64::from(gain < 1. - 1e-8);
                        max_error = max_error.max((f64::from(left[0]) - y).abs());
                    }
                    ensure(
                        max_error <= 1e-6 && after <= 0.980001,
                        "audition meter replay vs delivered WAV",
                    )?;
                    levels.push(json!({"excerpt":name,"rate":rate,"samples":wet.len(),"pre_protection_peak":before,"delivered_peak":after,
                        "max_reduction_db":-20.*min_gain.log10(),"attenuated_samples":reduced,"max_replay_error":max_error}));
                }
                Some(manifest["binary_sha256"].clone())
            }
            _ => None,
        };
        if let Some(b) = binary {
            ensure(b == image, "packaged image mismatch")?;
        }
        records.insert(suite,json!({"run":receipt["run_id"],"status":receipt["status"],"error":receipt["error"],"receipt_sha256":evidence::digest(&run.join("receipt.json"))?}));
    }
    Ok(
        json!({"all_measured_suites_passed":passed,"child_revision_executable_source":archived,"binary_sha256":image,"suites":records,"audition_protection":levels,"stereo_automation":stereo_and_automation()?}),
    )
}
