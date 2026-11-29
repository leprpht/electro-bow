//! Replay adapters. Expected values stay in candidate, bank, QR and clock.
use crate::{Result, ensure};
use electrobow_dsp::i1_replay::epoch::{Epoch, Input};
use serde_json::{Value, json};
use std::path::Path;

pub(crate) struct Replay {
    pub state: Epoch,
    ramp: u32,
}
impl Replay {
    pub fn new(fs: f64) -> Self {
        Self {
            state: Epoch::new(fs),
            ramp: (0.005 * fs).round() as u32,
        }
    }
    pub fn sample(&mut self, f: &[f64; 20], probe: i32) -> std::result::Result<[f64; 20], i32> {
        let v = self.state.probe(
            Input {
                hz: f[0],
                m5: f[1],
                q: f[2..6].try_into().unwrap(),
                coefficients: (&f[6..18]).try_into().unwrap(),
                observed: f[18] != 0.,
                permitted: f[19] != 0.,
            },
            self.ramp,
            probe,
        )?;
        let mut row = [0.; 20];
        row[..4].copy_from_slice(&v.correction);
        row[4..8].copy_from_slice(&v.wet);
        row[8..].copy_from_slice(&[
            v.scale,
            f64::from(v.trial),
            v.closed.into(),
            v.realized.into(),
            v.conditioned.into(),
            v.bridge.into(),
            v.available.into(),
            v.veto.into(),
            v.selected,
            v.phase,
            v.target,
            v.feasible.map_or(-1., f64::from),
        ]);
        Ok(row)
    }
}

pub fn numerics(dir: &Path) -> Result<Value> {
    let k = super::epoch::Kernel::Production;
    let packed = super::qr::cases(&k)?;
    let withdrawal = super::deadlines::withdrawal(&k)?;
    let paths = super::paths::production(dir)?;
    let capture = capture_checks()?;
    let arithmetic = json!({"faults":super::stereo::actual_faults(dir)?});
    crate::evidence::atomic(
        &dir.join("components.json"),
        &json!({"packed":packed,"withdrawal":withdrawal,"paths":paths,"capture":capture,"arithmetic":arithmetic}),
    )?;
    let joined = super::stereo::production_joined(dir)?;
    Ok(
        json!({"capture":capture,"packed":packed,"withdrawal":withdrawal,"paths":paths,"joined":joined,"arithmetic":arithmetic}),
    )
}

fn serial_reset() -> Result<Value> {
    use electrobow_dsp::i1_replay::{
        Host, Stereo,
        capture::Gesture,
        projection::{Support, Token},
    };
    let mut stream = Stereo::prepare(48000.).unwrap();
    let mut observations = Vec::new();
    for t in 0..=1459 {
        let generation = u64::from(t >= 500);
        let mut host = Host {
            reset: t == 500,
            ..Default::default()
        };
        // The right lane accepts 8 while the left rejects 1, then 100
        // (duplicate) and 101 with a stale generation before accepting 101.
        for (j, f) in host.lanes.iter_mut().enumerate() {
            let serial = match (j, t) {
                (0, 0..500) => 100,
                (0, 500..740) => 1,
                (0, 740..980) => 100,
                (0, _) => 101,
                (_, 0..500) => 7,
                _ => 8,
            };
            let token = Token {
                generation: if j == 0 && (980..1220).contains(&t) {
                    0
                } else {
                    generation
                },
                serial,
            };
            f.events.generation = generation;
            f.hz = 196.;
            f.speed = 0.1;
            f.signed_gain = 1.;
            if t == 0 || t == 500 || (j == 0 && matches!(t, 740 | 980 | 1220)) {
                f.events.gesture = if t >= 740 {
                    Gesture::Change(token)
                } else {
                    Gesture::Pick(token)
                };
            }
            if t == 239 || t == 739 || (j == 0 && matches!(t, 979 | 1219 | 1459)) {
                f.support = Some(Support {
                    owner: token,
                    tick: t,
                    hz: 196.,
                    quality: 0.95,
                    amplitude: 0.08,
                    floor: 0.00032,
                    movement: 0.5,
                    supported: true,
                    compatible: true,
                });
                f.events.confirm = Some((token, t));
                f.events.launch = Some((token, 1));
            }
        }
        stream
            .tick(&host)
            .map_err(|e| format!("serial case fault {e}"))?;
        if matches!(t, 239 | 500 | 739 | 979 | 1219 | 1459) {
            let live = stream
                .lanes
                .each_ref()
                .map(|l| l.capture.live.map(|(q, id)| (q.generation, q.serial, id)));
            let expected = match t {
                239 => [Some((0, 100, 1)), Some((0, 7, 1))],
                500 => [None, None],
                1459 => [Some((1, 101, 1)), Some((1, 8, 1))],
                _ => [None, Some((1, 8, 1))],
            };
            ensure(live == expected, "per-lane source serial across reset")?;
            observations.push(json!({"tick":t,"live":live}));
        }
    }
    Ok(json!(observations))
}

fn capture_checks() -> Result<Value> {
    use electrobow_dsp::i1_replay::{
        Controller, Host, Stereo,
        capture::{Events, Gesture},
        projection::{Support, Token},
    };
    let mut cases = Vec::new();
    for (fs, expiry) in [(48000., 5760), (192000., 23040), (32008.333333333336, 3842)] {
        for delta in [-1, 0, 1] {
            let mut state = Stereo::prepare(fs).ok_or("prepare expiry")?;
            ensure(
                state.prepared.acquisition_expiry_ticks == expiry,
                "prepared exact expiry",
            )?;
            let hop = state.prepared.a2_hop;
            let at = (expiry as i64 + delta) as usize;
            let owner = Token {
                generation: 0,
                serial: 1,
            };
            for t in 0..=at {
                let mut f = Controller {
                    hz: 196.,
                    speed: 0.1,
                    force: 1.8 * 0.1 / 1.65,
                    signed_gain: 1.,
                    ..Default::default()
                };
                if t == 0 {
                    f.events.gesture = Gesture::Pick(owner);
                }
                if (t + 1) % hop == 0 {
                    f.support = Some(Support {
                        owner,
                        tick: t as u64,
                        hz: 196.,
                        amplitude: 0.1,
                        quality: 0.95,
                        floor: 0.00032,
                        movement: 0.5,
                        supported: true,
                        compatible: true,
                    });
                }
                if t == at {
                    f.events.confirm = Some((owner, t as u64));
                    f.events.launch = Some((owner, 1));
                }
                state
                    .tick(&Host {
                        lanes: [f; 2],
                        ..Default::default()
                    })
                    .map_err(|s| format!("expiry site {s}"))?;
            }
            ensure(
                state.lanes[0].capture.live.is_some() == (delta < 0),
                "elapsed acquisition eligibility",
            )?;
            cases.push(json!({"rate":fs,"at":at,"launch":delta<0}));
        }
    }
    let mut max_error = 0f64;
    let mut publications = 0;
    for kind in ["complete", "missing-A2", "missing-I1"] {
        let expected = super::clock::uneven(kind)?;
        let mut rows = expected.iter().peekable();
        let mut s = Stereo::prepare(47001.).unwrap();
        let owner = Token {
            generation: 1,
            serial: 1,
        };
        for t in 0..14500usize {
            let src = (1..=10)
                .map(|k| {
                    0.12 * (std::f64::consts::TAU * 196. * f64::from(k) * (t as f64 / 47001.)).cos()
                        / f64::from(k).powf(0.7)
                })
                .sum();
            let mut f = Controller {
                events: Events::default(),
                hz: 196.,
                speed: 0.1,
                signed_gain: 1.,
                ..Default::default()
            };
            f.events.generation = 1;
            if t == 20 {
                f.events.gesture = Gesture::Pick(owner);
            }
            if t == 488 {
                f.events.confirm = Some((owner, 5000));
            }
            if t == 2614 {
                f.events.launch = Some((owner, 1));
            }
            if (253..=2603).contains(&t)
                && (t - 253) % 235 == 0
                && !(kind == "missing-A2" && t == 2603)
            {
                f.support = Some(Support {
                    owner,
                    tick: t as u64,
                    hz: 196.,
                    amplitude: 0.08,
                    quality: 0.95,
                    floor: 0.00032,
                    movement: 0.5,
                    supported: true,
                    compatible: true,
                });
            }
            if t >= 254 && (t - 254) % 236 == 0 && !(kind == "missing-I1" && t == 2614) {
                f.identity_stamp = Some((1, t as u64));
            }
            s.tick(&Host {
                reset: t == 19,
                pre_swell: [src; 2],
                lanes: [f; 2],
                ..Default::default()
            })
            .map_err(|s| format!("uneven capture site {s}"))?;
            if rows.peek().is_some_and(|r| r["tick"] == t) {
                let r = rows.next().unwrap();
                let cap = &s.lanes[0].capture;
                ensure(
                    cap.live.map(|(_, id)| id) == r["epoch"].as_u64(),
                    "uneven epoch",
                )?;
                if let Some(window) = r["window"].as_array() {
                    let (first, center, end) = cap.last_window.ok_or("missing capture window")?;
                    ensure(
                        window[0] == first
                            && window[1] == end
                            && window[2].as_i64().map(i128::from) == Some(center),
                        "source support endpoints",
                    )?;
                }
                let db = cap.published.map_or([0.; 12], |f| f.db);
                let actual: [f64; 12] = serde_json::from_value(r["published"].clone())?;
                for (v, w) in db.into_iter().zip(actual) {
                    max_error = max_error.max((v - w).abs());
                }
                if r["actions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|v| v == "publish")
                {
                    ensure(
                        cap.published.is_some_and(|f| f.snapshot + 236 == t as u64),
                        "exact publication tick",
                    )?;
                    publications += 1;
                }
            }
        }
        ensure(rows.next().is_none(), "capture clock coverage")?;
    }
    ensure(
        max_error <= 2e-11 && publications > 0,
        "independent chronological capture",
    )?;
    Ok(
        json!({"serial_reset":serial_reset()?,"expiry":cases,"uneven_publications":publications,"max_feature_db_error":max_error}),
    )
}

pub fn controls(dir: &Path) -> Result<Value> {
    use electrobow_dsp::i1_replay::{
        Controller, Host, Receipt, Stereo, Update,
        capture::Gesture,
        projection::{Support, Token},
    };
    let k = super::epoch::Kernel::Production;
    let withdrawal = super::deadlines::withdrawal(&k)?;
    let capture = capture_checks()?;
    let paths = super::paths::production(dir)?;
    let mut stereo = Stereo::prepare(48000.).unwrap();
    let exe = crate::replay::build(dir, None)?;
    let n = 1700;
    let mut trajectory = Vec::new();
    for _ in 0..n {
        for v in [196f64, 0.1, 1.8 * 0.1 / 1.65] {
            trajectory.extend(v.to_le_bytes());
        }
    }
    let carrier = crate::electrical::carrier::scheduled(&exe, 48000, n, &trajectory)?;
    let token = Token {
        generation: 0,
        serial: 1,
    };
    let mut previous = [0.; 2];
    for t in 0..1700 {
        let mut f = Controller {
            hz: 196.,
            speed: 0.1,
            force: 1.8 * 0.1 / 1.65,
            signed_gain: -1.4,
            energy: if t <= 239 { 0. } else { 0.63 },
            depth: 0.5,
            ..Default::default()
        };
        if t == 0 {
            f.events.gesture = Gesture::Pick(token);
        }
        if t == 239 {
            f.support = Some(Support {
                owner: token,
                tick: t as u64,
                hz: 196.,
                quality: 0.9,
                amplitude: 0.12,
                floor: 0.00032,
                movement: 0.5,
                supported: true,
                compatible: true,
            });
            f.events.confirm = Some((token, 239));
            f.events.launch = Some((token, 1));
            f.receipt = Update::Grant(Receipt {
                epoch: 1,
                generation: 0,
                rate: 48000.,
                issued: 239,
                through: 3000,
                ranges: [[65., 1320.], [0., 0.16], [0., 1.], [0., 1.]],
            });
        }
        let character = t as f64 / 1800.;
        let direct = 0.125;
        if t == 1200 {
            stereo.lanes[0].monitor.phase = f64::INFINITY;
        }
        let pair = stereo
            .tick(&Host {
                character,
                direct: [direct; 2],
                lanes: [f; 2],
                ..Default::default()
            })
            .map_err(|e| format!("emitter fault {e}"))?;
        let lane = &stereo.lanes[0];
        let s = pair[0];
        let q = if t >= 239 { carrier[t - 239][26] } else { 0. };
        let live = (239..1200).contains(&t);
        let cache = if live {
            let signed = f.signed_gain * q;
            ensure(s.signed.to_bits() == signed.to_bits(), "signed gain")?;
            let p = f.energy * signed;
            ensure(s.product.to_bits() == p.to_bits(), "signed product")?;
            previous = [f.energy, p];
            previous
        } else if (1200..1440).contains(&t) {
            previous.map(|v| (1439 - t) as f64 / 240. * v)
        } else {
            [0.; 2]
        };
        ensure(
            lane.fault == if t == 1200 { Some(1) } else { None },
            "phase fault ownership",
        )?;
        ensure(
            lane.invalidations == u64::from(t >= 1200),
            "single invalidation",
        )?;
        ensure(
            lane.physical == t.saturating_sub(238).min(962) as u64
                && lane.physical == lane.electrical_commits,
            "same-call physical commit",
        )?;
        ensure(
            s.energy == cache[0] && s.product.to_bits() == cache[1].to_bits(),
            "independent cached fade",
        )?;
        let mix = (1. - character * cache[0]) * direct + character * cache[1];
        ensure(
            s.mix.to_bits() == mix.to_bits() && s.sample.to_bits() == (mix as f32).to_bits(),
            "live Character mix",
        )?;
    }
    Ok(
        json!({"timing_controls":super::resources::timing_controls::run()?,"joined_frames":n,"withdrawal":withdrawal,"capture":capture,"paths":paths}),
    )
}

const STAGE_09_AUDIO: &str = "932f14753446ac3a96bfc089bba8a4eb446f8e3d1676dd9899bb82ca7b81abfc";
pub fn listening(dir: &Path) -> Result<Value> {
    use crate::{
        electrical::{acoustic::listening::canonical_archive, carrier, scheduled_taps},
        observation::float_wav,
        recordings::{self, scoring},
    };
    let exe = crate::replay::build(dir, None)?;
    let mut clips = Vec::new();
    for kind in ["steady", "bend", "vibrato", "veto"] {
        let (hz, depth, control) = super::motion::schedule(kind, 48000);
        let n = 96000;
        let raw = carrier::scheduled(&exe, 48000, n, &control[..24 * n])?;
        let fourth = scheduled_taps(
            &exe,
            48000.,
            &raw.iter().map(|r| r[21]).collect::<Vec<_>>(),
            |i| depth[i],
        )?;
        let mut state = Replay::new(48000.);
        let mut expected = super::candidate::Candidate::new(48000.);
        let mut y = Vec::new();
        let mut neutral = Vec::new();
        let mut delay = [0.; 12];
        let alpha = -(-1f64 / 720.).exp_m1();
        for i in 0..n {
            let mut f = [0.; 20];
            f[0] = hz[i];
            f[1] = raw[i][11];
            f[2..5].copy_from_slice(&raw[i][25..28]);
            f[5] = fourth[i][3];
            for k in 0..12 {
                let target = [-0.4376586748096509, 0.7782794100389229]
                    [(k + usize::from(kind == "veto" && i >= 48000)) % 2];
                f[6 + k] = if kind == "veto" {
                    let c = alpha.mul_add(target, delay[k]);
                    delay[k] = (1. - alpha) * c;
                    c
                } else {
                    target
                };
            }
            f[18] = f64::from(!(kind == "veto" && (64800..74400).contains(&i)));
            f[19] = 1.;
            let v = state
                .sample(&f, 0)
                .map_err(|s| format!("audio at {i} site {s}"))?;
            let mut row = [0.; 20];
            expected
                .tick(&f, &mut row, 0)
                .map_err(|s| format!("reference site {s}"))?;
            ensure(
                v.map(f64::to_bits) == row.map(f64::to_bits),
                "engineering audio production differential",
            )?;
            y.push(v[7]);
            neutral.push(f[5]);
        }
        clips.push((kind.to_owned(), y, [24000, 48000]));
        if kind == "vibrato" {
            clips.push(("neutral-vibrato".into(), neutral, [24000, 48000]));
        }
    }
    let c = carrier::cases()?
        .remove("steady_48000_196_R1.8_V0.1_3s")
        .ok_or("G3 carrier")?;
    let raw = carrier::render(&exe, &c)?;
    let q = raw
        .iter()
        .map(|r| [r[25], r[26], r[27], r[26]])
        .collect::<Vec<_>>();
    for name in ["techs-P1-60", "techs-P2-60"] {
        let (_, x) = recordings::read(
            &Path::new("tools/validation/fixtures/acoustic").join(format!("{name}.wav")),
        )?;
        let start = x.iter().position(|v| v.abs() > 0.01).ok_or("DI attack")?;
        let di = &x[start..];
        let schedule = super::capture::updates(di, 48000, 196.)?;
        let wet =
            scoring::render_updates(&raw, &q, 196., &super::epoch::Kernel::Production, &schedule)?;
        clips.push((
            format!("{name}-held"),
            wet[wet.len() - 48000..].iter().map(|v| v[0]).collect(),
            [0, 48000],
        ));
        clips.push((format!("{name}-DI"), di[..19200].to_vec(), [2880, 10560]));
    }
    let mut entries = Vec::new();
    let mut manifest = serde_json::Map::new();
    for (name, x, [a, b]) in clips {
        let rms = (x[a..b].iter().map(|v| v * v).sum::<f64>() / (b - a) as f64).sqrt();
        ensure(rms.is_finite() && rms > 0., "listening anchor")?;
        manifest.insert(
            name.clone(),
            json!({"engineering_gain":1.,"matched_gain":0.1/rms,"anchor":[a,b],"frames":x.len()}),
        );
        for (folder, gain) in [("engineering", 1.), ("matched", 0.1 / rms)] {
            let file = format!("{folder}/{name}.wav");
            let bytes = float_wav(
                48000,
                &x.iter().map(|v| (v * gain) as f32).collect::<Vec<_>>(),
            );
            entries.push((file, bytes));
        }
    }
    entries.push(("gains.json".into(), serde_json::to_vec_pretty(&manifest)?));
    entries.push((
        "ATTRIBUTION.md".into(),
        std::fs::read("tools/validation/fixtures/acoustic/ATTRIBUTION.md")?,
    ));
    use sha2::{Digest, Sha256};
    let members: std::collections::BTreeMap<_, _> = entries
        .iter()
        .map(|(name, bytes)| (name, format!("{:x}", Sha256::digest(bytes))))
        .collect();
    let reference =
        crate::evidence::strict(include_bytes!("../../contracts/i1-stage09-audio.json"))?;
    let matches = json!(members) == reference;
    let archive = if matches {
        STAGE_09_AUDIO.to_owned()
    } else {
        canonical_archive(&entries, &dir.join("stage-09-listening.zip"))?;
        crate::evidence::digest(&dir.join("stage-09-listening.zip"))?
    };
    Ok(
        json!({"clips":manifest,"archive":archive,"members":members,"stage09_identical":matches,"owner_verdict":null}),
    )
}

pub(crate) fn validate(suite: &str, v: &Value, dir: &Path) -> Result<()> {
    let required = |keys: &[&str]| {
        ensure(
            v.as_object().is_some_and(|o| {
                o.len() == keys.len()
                    && keys.iter().all(|&k| o.get(k).is_some_and(|x| !x.is_null()))
            }),
            "production result inventory",
        )
    };
    let read =
        |name: &str| -> Result<Value> { crate::evidence::strict(&std::fs::read(dir.join(name))?) };
    match suite {
        "integrated-performance" | "integrated-stress" => {
            crate::integrated::timing::grade(dir, v, suite == "integrated-stress")?
        }
        "integrated-acoustic" => crate::integrated::acoustic::grade(dir, v)?,
        "integrated-package" => crate::package::boundaries::grade(v)?,
        "integrated-audition" => crate::package::audition::grade(dir, v)?,
        "integrated-engine" => crate::integrated::grade(dir, v)?,
        "pitch-final" => ensure(
            crate::pitch::final_a2::grade(dir)? == *v,
            "final pitch result contract",
        )?,
        "i1-production-controls" => {
            required(&[
                "joined_frames",
                "paths",
                "capture",
                "withdrawal",
                "timing_controls",
            ])?;
            ensure(
                v["timing_controls"] == super::resources::timing_controls::run()?
                    && v["joined_frames"] == 1700
                    && v["paths"]["frames"] == 24000
                    && v["capture"] == capture_checks()?
                    && v["withdrawal"]
                        == super::deadlines::withdrawal(&super::epoch::Kernel::Production)?,
                "graded production control coverage",
            )?;
        }
        "i1-production-numerics" => {
            required(&[
                "capture",
                "packed",
                "withdrawal",
                "arithmetic",
                "paths",
                "joined",
            ])?;
            ensure(
                v["packed"] == super::qr::cases(&super::epoch::Kernel::Production)?
                    && v["capture"] == capture_checks()?
                    && v["withdrawal"]
                        == super::deadlines::withdrawal(&super::epoch::Kernel::Production)?
                    && v["arithmetic"]["faults"]
                        .as_object()
                        .is_some_and(|r| r.len() == 18)
                    && v["joined"] == read("joined.json")?
                    && v["joined"].as_array().is_some_and(|r| {
                        r.len() == 5
                            && r.iter().all(|c| {
                                c["mismatches_product_mix_f32_cache"] == json!([0, 0, 0, 0])
                            })
                    }),
                "graded production numerical coverage",
            )?;
        }
        "i1-production-mutants" => {
            required(&["variants"])?;
            let variants = read("mutations.json")?;
            ensure(
                v["variants"] == variants
                    && variants.as_object().is_some_and(|o| {
                        o.len() == 14
                            && o.values().all(|r| {
                                r["exit"] == 1
                                    && r["actual"]["status"] == "failed"
                                    && r["actual"]["error"] == r["expected"]
                                    && r["actual"]["executable_sha256"] == r["executable_sha256"]
                            })
                    }),
                "executed production mutations",
            )?;
        }
        "i1-production-memory" => {
            required(&[
                "inventory",
                "live_alloc_realloc_free",
                "partition_samples",
                "fault",
                "reset",
                "stack_high_water",
            ])?;
            ensure(
                v["live_alloc_realloc_free"] == json!([0, 0, 0])
                    && v["partition_samples"] == 20000
                    && v["inventory"].as_array().is_some_and(|rs| {
                        rs.len() == 43
                            && rs.iter().all(|r| {
                                r["analysis_including_descriptors"]
                                    .as_u64()
                                    .is_some_and(|n| n <= 65536)
                                    && r["total"].as_u64().is_some_and(|n| n <= 838860)
                                    && r["band_raw_host_allocated_bytes"]
                                        == json!([262144, 196608, 65536])
                            })
                    }),
                "production storage and allocation evidence",
            )?;
        }
        "i1-production-denormal" => ensure(
            *v == read("denormal.json")?
                && v["median_ratio"]
                    .as_f64()
                    .is_some_and(|n| n > 0. && n <= 2.)
                && v["batches"][1]["subnormal_output_ticks"]
                    .as_u64()
                    .is_some_and(|n| n > 0)
                && v["batches"][1]["histories"] == json!([true, true]),
            "active subnormal evidence",
        )?,
        "i1-production-audio" => ensure(
            v["stage09_identical"] == true
                && v["archive"] == STAGE_09_AUDIO
                && v["members"]
                    == crate::evidence::strict(include_bytes!(
                        "../../contracts/i1-stage09-audio.json"
                    ))?
                && v["clips"].as_object().is_some_and(|o| o.len() == 9)
                && v.get("owner_verdict") == Some(&Value::Null),
            "production audition manifest",
        )?,
        "i1-production-timing" | "i1-production-stress" | "i1-production-probe" => {
            super::resources::matrix::validate(suite, v, dir)?
        }
        _ => {}
    }
    Ok(())
}
