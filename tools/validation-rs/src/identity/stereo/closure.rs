//! Acceptance side. Derive the normalized stream from the scheduled carrier,
//! independent four-bank implementation and rectangular full-window QR.
use super::*;
use crate::evidence;
use crate::identity::{Bank, paths, stereo_clock};
use std::io::{BufWriter, Write};

fn normalized(schedule: &stereo_clock::Schedule, paths: &[Carrier]) -> Result<Vec<Option<f64>>> {
    let mut samples = vec![None; N];
    let mut start = 0;
    while start < schedule.len() {
        let (t, owner, _) = schedule[start];
        let end = (start + 1..schedule.len())
            .find(|&j| schedule[j].1 != owner)
            .unwrap_or(schedule.len());
        let stop = schedule.get(end).map_or(N, |s| s.0);
        if let Some(id) = owner {
            let path = &paths[id - 1];
            let mut bank = Bank::new(RATE)?;
            let mut coefficients = [0.; 12];
            let mut frames = Vec::new();
            let mut corrections = Vec::new();
            let mut slot = start;
            for tick in t..stop {
                if slot + 1 < end && schedule[slot + 1].0 == tick {
                    slot += 1;
                }
                let i = tick - t;
                let mut f = [0.; 20];
                f[..6].copy_from_slice(&[
                    path.pitch[i],
                    path.rows[i][11],
                    path.rows[i][25],
                    path.rows[i][26],
                    path.rows[i][27],
                    path.delivery[i][3],
                ]);
                for (c, target) in coefficients.iter_mut().zip(schedule[slot].2) {
                    *c += -(-1. / (0.015 * RATE)).exp_m1() * (target - *c);
                }
                f[6..18].copy_from_slice(&coefficients);
                f[18] = f64::from(!(6200..7100).contains(&tick));
                f[19] = 1.;
                let mut row = [0.; 17];
                row[0] = f[0];
                row[1..].copy_from_slice(&f[2..18]);
                corrections.push(bank.apply(&row)?[..4].try_into()?);
                frames.push(f);
            }
            let oracle = paths::drive(&frames, &corrections, RATE)?;
            for (dest, wet) in samples[t..stop].iter_mut().zip(oracle.wet) {
                *dest = Some(wet[3]);
            }
        }
        start = end;
    }
    Ok(samples)
}

fn character(t: usize) -> f64 {
    match t % 181 {
        0..=25 => 0.,
        26..=53 => 1.,
        i => (i as f64 - 53.) / 128.,
    }
}
fn right_direct(t: usize) -> f64 {
    -0.625 * stereo_clock::input(t) + 0.03125
}
fn gain(lane: usize, t: usize) -> f64 {
    match (lane, t) {
        (0, 0..9719) => 1.,
        (0, 9719..15599) => -1.4,
        (0, _) => 0.08,
        (_, 0..9719) => -1.4,
        (_, 9719..15599) => 0.08,
        _ => -0.625,
    }
}

fn joined(out: &Path) -> Result<Value> {
    let exe = replay::build(out, None)?;
    let paths = [render(&exe, 1)?, render(&exe, 2)?, render(&exe, 3)?];
    let nominal = stereo_clock::schedule(None)?;
    let nominal_wet = normalized(&nominal, &paths)?;
    let kernel = Kernel::Corrected;
    let mut summaries = Vec::new();
    // Complete the unbroken lifecycle, then retire either lane from corrupt state.
    for (case, damaged, poison, reset) in [
        ("ordinary", None, 0., None),
        ("stored-max", Some(0), f64::MAX, None),
        ("stored-nan", Some(1), f64::NAN, None),
        ("stored-infinity", Some(1), f64::INFINITY, None),
        ("transport", Some(0), f64::MAX, Some(9860)),
    ] {
        // Fractional E during the attack of the replacement epoch.
        let detection = 9820;
        let after = stereo_clock::schedule(Some(detection))?;
        let after_wet = normalized(&after, &paths)?;
        let mut producer = StereoTransaction::new(&kernel);
        if let Some(j) = damaged {
            producer.lanes[j].challenge = Some(Challenge {
                tick: detection,
                probe: 0,
                site: 1,
                operand: Operand::StoredPhase(poison),
            });
        }
        let mut writer = BufWriter::new(std::fs::File::create(out.join(format!("{case}.f64le")))?);
        let mut preceding = [[0.; 2]; 2];
        let mut witness = Value::Null;
        let mut committed = Value::Null;
        let mut max_error = 0f64;
        for host in 0..N {
            if Some(host) == reset {
                preceding = [[0.; 2]; 2];
            }
            let tick = if let Some(at) = reset.filter(|at| host >= *at) {
                host - at
            } else {
                host
            };
            let schedules = std::array::from_fn(|j| {
                if damaged == Some(j) && reset.is_none_or(|at| host < at) {
                    &after
                } else {
                    &nominal
                }
            });
            let controls = std::array::from_fn(|j| HostMix {
                direct: if j == 0 {
                    stereo_clock::input(tick)
                } else {
                    right_direct(tick)
                },
                character: character(tick),
                energy: envelope(tick),
                signed_gain: gain(j, tick),
            });
            let emitted = producer.process(Some(host) == reset, schedules, controls, &paths)?;
            for (j, emission) in emitted.iter().enumerate() {
                let failing = damaged == Some(j) && reset.is_none_or(|at| host < at);

                let independent = if failing { &after_wet } else { &nominal_wet };
                let signed_gain = gain(j, tick);
                let r = emission.trace;
                let sample = emission.sample;
                let direct = if j == 0 {
                    stereo_clock::input(tick)
                } else {
                    right_direct(tick)
                };
                let c = character(tick);
                let fading = failing && (detection..detection + 240).contains(&tick);

                let mut signed = 0.;
                let pair = if fading {
                    let index = tick - detection;
                    ensure(
                        r[13] == index as f64
                            && r[4] == 1.
                            && emission.site == if index == 0 { 1 } else { 0 },
                        "PHASE fade and single retirement",
                    )?;
                    if index == 0 {
                        let i = tick - 9719;
                        let raw = &paths[1].rows[i];
                        committed = json!({"tick":tick,"index":i,"physical":&raw[..22],"q":[raw[25],raw[26],raw[27],r[6]],"depth":r[5]});

                        ensure(
                            r[..4] == [2., (tick - 9719) as f64, 1., 1.]
                                && r[6].to_bits() == paths[1].delivery[tick - 9719][3].to_bits(),
                            "phase detection commit",
                        )?;
                    } else {
                        ensure(r[2..4] == [0., 0.], "physical replay during fade")?;
                    }
                    let s = (239 - index) as f64 / 240.;
                    [s * preceding[j][0], s * preceding[j][1]]
                } else if let Some(w) = independent[tick] {
                    let launch = if tick < 9719 {
                        479
                    } else if tick < 15599 {
                        9719
                    } else {
                        15599
                    };
                    ensure(
                        r[1] == (tick - launch) as f64 && r[2..4] == [1., 1.],
                        "fresh or unaffected lane progression",
                    )?;
                    max_error = max_error.max((sample.normalized - w).abs());
                    ensure(
                        sample.normalized.to_bits() == w.to_bits(),
                        "independent normalized wet",
                    )?;

                    signed = signed_gain * w;
                    let e = envelope(tick);
                    [e, e * signed]
                } else {
                    ensure(r[2..4] == [0., 0.], "idle lane commit")?;
                    [0.; 2]
                };
                ensure(
                    sample.direct.to_bits() == direct.to_bits()
                        && sample.character == c
                        && sample.gain == signed_gain
                        && sample.energy == pair[0],
                    "authoritative delivery inputs",
                )?;
                if !fading && independent[tick].is_some() {
                    ensure(
                        sample.signed.to_bits() == (signed_gain * sample.normalized).to_bits()
                            && sample.signed.to_bits() == signed.to_bits(),
                        "signed gain times normalized wet",
                    )?;
                    ensure(
                        sample.product.to_bits() == (pair[0] * sample.signed).to_bits(),
                        "P == E*(signed_gain*wet)",
                    )?;
                }
                let mix = (1. - c * pair[0]) * direct + c * pair[1];
                let ordered = (1. - c * sample.energy) * direct + c * sample.product;
                ensure(
                    sample.product.to_bits() == pair[1].to_bits(),
                    "independent emitted wet product",
                )?;
                ensure(
                    sample.mix.to_bits() == ordered.to_bits()
                        && sample.mix.to_bits() == mix.to_bits(),
                    if fading {
                        "cached-fade A4 mix"
                    } else {
                        "live A4 mix"
                    },
                )?;
                ensure(
                    sample.output.to_bits() == (mix as f32).to_bits()
                        && sample.output.to_bits() == (sample.mix as f32).to_bits(),
                    "emitted binary32",
                )?;
                if !fading {
                    preceding[j] = pair;
                }
                let cache = if fading && tick == detection + 239 {
                    [0.; 2]
                } else {
                    preceding[j]
                };
                ensure(
                    [r[11], r[12]].map(f64::to_bits) == cache.map(f64::to_bits),
                    "independent published cache",
                )?;
                if fading && tick == detection + 239 {
                    ensure(sample.product == 0., "terminal zero product")?;
                    preceding[j] = [0.; 2];
                }
                let words = [
                    host as f64,
                    j as f64,
                    sample.normalized,
                    signed_gain,
                    sample.signed,
                    sample.energy,
                    c,
                    direct,
                    sample.product,
                    sample.mix,
                    f64::from(sample.output),
                    r[11],
                    r[12],
                    f64::from(emission.site),
                    r[13],
                    r[2],
                    r[3],
                    r[4],
                    r[0],
                    r[1],
                ];
                writer.write_all(words.map(f64::to_le_bytes).as_flattened())?;
                if host == if failing { detection } else { 480 }
                    && (damaged == Some(j) || damaged.is_none() && j == 0)
                {
                    witness = json!(words);
                }
            }
        }
        writer.flush()?;
        summaries.push(json!({"case":case,"damaged_lane":damaged,"ticks":N,"max_normalized_error":max_error,"witness":witness,"detection_commit":committed}));
    }
    Ok(
        json!({"columns":["host","lane","normalized","signed_gain","signed_wet","emitted_E","character","direct","emitted_P","A4","converted_f32_exact_as_f64","cache_E","cache_P","fault_site","fade_index","guide_commit","o2_commit","invalidations","epoch","physical_index"],"cases":summaries}),
    )
}
pub fn qualify(out: &Path) -> Result<Value> {
    let deadlines = crate::identity::deadlines::corrected()?;
    let joined = joined(out)?;
    let faults = fault_cases(out, &Kernel::Corrected)?;
    let qr = crate::identity::qr::corrected()?;
    let layout = crate::identity::layout::prepared()?;
    Ok(
        json!({"joined":joined,"withdrawal":deadlines,"packed":qr,"layout":layout,"arithmetic":faults}),
    )
}

/// A receipt authenticates the submitted bytes. Establish what those bytes
/// should contain from the registered fixtures and the independent graders.
struct GradedContract {
    results: Value,
    traces: std::collections::BTreeMap<String, String>,
}
impl GradedContract {
    fn replay() -> Result<Self> {
        let scratch = tempfile::tempdir()?;
        let results = qualify(scratch.path())?;
        let mut traces = std::collections::BTreeMap::new();
        for case in results["joined"]["cases"]
            .as_array()
            .ok_or("graded stereo cases")?
        {
            let name = format!(
                "{}.f64le",
                case["case"].as_str().ok_or("graded stereo case name")?
            );
            traces.insert(name.clone(), evidence::digest(&scratch.path().join(name))?);
        }
        Ok(Self { results, traces })
    }
}

pub(crate) fn validate_contract(results: &Value, run: &Path) -> Result<()> {
    const SECTIONS: [&str; 5] = ["joined", "withdrawal", "packed", "arithmetic", "layout"];
    let sections = results
        .as_object()
        .ok_or("corrected contract results object")?;
    for name in SECTIONS {
        let present = match name {
            "withdrawal" | "packed" => results[name].as_array().is_some_and(|v| !v.is_empty()),
            _ => results[name].as_object().is_some_and(|v| !v.is_empty()),
        };
        ensure(present, &format!("required i1-contract section {name}"))?;
    }
    ensure(
        sections.len() == SECTIONS.len(),
        "corrected contract section inventory",
    )?;

    // Multiple child/artifact reads in one process share only the locally
    // graded expectation. Every submitted report and trace is checked anew.
    static REFERENCE: std::sync::OnceLock<std::result::Result<GradedContract, String>> =
        std::sync::OnceLock::new();
    let reference = REFERENCE
        .get_or_init(|| GradedContract::replay().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| format!("corrected contract reference: {e}"))?;
    for name in SECTIONS {
        ensure(
            results[name] == reference.results[name],
            &format!("graded i1-contract section {name}"),
        )?;
    }
    for (file, expected) in &reference.traces {
        ensure(
            evidence::digest(&run.join(file))? == *expected,
            &format!("graded i1-contract trace {file}"),
        )?;
    }
    Ok(())
}

/// Drive production with the raw DI, winning gestures and stamped controls.
/// The expected capture, guide rows, bank, QR and fade run on independent state.
pub(in crate::identity) fn production_joined(out: &Path) -> Result<Value> {
    use electrobow_dsp::i1_replay::{
        Controller, Host, Receipt, Stereo, Update,
        capture::{Events, Gesture},
        projection::{Support, Token},
    };
    let exe = replay::build(out, None)?;
    let paths = [render(&exe, 1)?, render(&exe, 2)?, render(&exe, 3)?];
    let detection = 9820;
    let ordinary = stereo_clock::schedule(None)?;
    let injured = stereo_clock::schedule(Some(detection))?;
    let full = [
        normalized(&ordinary, &paths)?,
        normalized(&injured, &paths)?,
    ];
    let (chron, features) = stereo_clock::reconstruct(None, true)?;
    let (chron_cut, features_cut) = stereo_clock::reconstruct(Some(detection), true)?;
    let nominal = normalized(&chron, &paths)?;
    let interrupted = normalized(&chron_cut, &paths)?;
    let mut results = Vec::new();
    for (label, damaged, poison, reset) in [
        ("ordinary", None, 0., None),
        ("maximum", Some(0), f64::MAX, None),
        ("nan", Some(1), f64::NAN, None),
        ("infinity", Some(1), f64::INFINITY, None),
        ("reset", Some(0), f64::MAX, Some(9860)),
    ] {
        let mut stereo = Stereo::prepare(RATE).ok_or("production prepare")?;
        let mut preceding = [[0.; 2]; 2];
        let mut full_preceding = [[0.; 2]; 2];
        let mut full_counts = [0u64; 4];
        let mut worst = 0f64;
        let mut commits = [0; 2];
        let mut mismatches = [0u64; 4];
        let mut first = None;
        let mut first_feature = None;
        let mut samples = Sha256::new();
        for host_tick in 0..N {
            let origin = reset.filter(|&r| r <= host_tick).unwrap_or(0);
            let t = host_tick - origin;
            let generation = u64::from(origin > 0);
            let epoch = if t < 9719 {
                1
            } else if t < 15599 {
                2
            } else {
                3
            };
            let age = t.saturating_sub([479, 9719, 15599][epoch - 1]);
            let path = &paths[epoch - 1];
            let mut host = Host {
                reset: reset == Some(host_tick),
                character: character(t),
                pre_swell: [stereo_clock::input(t); 2],
                direct: [stereo_clock::input(t), right_direct(t)],
                ..Default::default()
            };
            for (j, dest) in host.lanes.iter_mut().enumerate() {
                let token = Token {
                    generation,
                    serial: 3 * generation
                        + if t < 9479 {
                            1
                        } else if t < 15000 {
                            2
                        } else {
                            3
                        },
                };
                let mut e = Events {
                    generation,
                    ..Default::default()
                };
                match t {
                    0 | 9479 | 15000 => e.gesture = Gesture::Pick(token),
                    7679 => e.gesture = Gesture::Hold,
                    13000 => e.gesture = Gesture::Mute,
                    14680 => e.dispose = Some(2),
                    _ => {}
                }
                let launch = matches!(t, 479 | 9719 | 15599);
                if launch {
                    e.confirm = Some((token, host_tick as u64 + 1000));
                    e.launch = Some((token, epoch as u64));
                }
                if t == 9719 {
                    e.dispose = Some(1);
                }
                let due = (t + 1) % 240 == 0;
                *dest = Controller {
                    events: e,
                    support: due.then_some(Support {
                        owner: token,
                        tick: host_tick as u64,
                        hz: 196.,
                        quality: 0.95,
                        amplitude: 0.08,
                        floor: 0.00032,
                        movement: 0.5,
                        supported: !(7679..9479).contains(&t),
                        compatible: true,
                    }),
                    identity_stamp: due.then_some((generation, host_tick as u64)),
                    receipt: if launch {
                        Update::Grant(Receipt {
                            generation,
                            epoch: epoch as u64,
                            rate: RATE,
                            issued: host_tick as u64,
                            through: u64::MAX,
                            ranges: [[65., 1320.], [0., 0.16], [0., 1.], [0., 1.]],
                        })
                    } else {
                        Update::Keep
                    },
                    observed: !(6200..7100).contains(&t),
                    hz: path.pitch[age],
                    speed: 0.1,
                    force: if epoch == 1 && age >= 8000 {
                        0.
                    } else {
                        1.8 * 0.1 / 1.65
                    },
                    depth: path.depths[age],
                    energy: envelope(t),
                    signed_gain: gain(j, t),
                };
            }
            if let Some(j) = damaged
                && host_tick == detection
            {
                stereo.lanes[j].monitor.phase = poison;
            }
            let pair = stereo
                .tick(&host)
                .map_err(|s| format!("production tick {host_tick} site {s}"))?;
            for (j, value) in pair.into_iter().enumerate() {
                let lane = &stereo.lanes[j];
                let affected = damaged == Some(j) && origin == 0;
                let wet = if affected { interrupted[t] } else { nominal[t] };
                let f = if affected {
                    &features_cut[t]
                } else {
                    &features[t]
                };
                let observed = |slot: Option<electrobow_dsp::i1_replay::projection::Feature>| {
                    slot.map(|v| {
                        (
                            v.owner.generation,
                            v.owner.serial,
                            v.snapshot,
                            v.db.map(f64::to_bits),
                        )
                    })
                };
                let expected_feature = |slot: Option<(u32, usize, [f64; 12])>| {
                    slot.map(|(s, t, db)| {
                        (
                            generation,
                            3 * generation + u64::from(s),
                            (origin + t) as u64,
                            db.map(f64::to_bits),
                        )
                    })
                };
                ensure(
                    observed(lane.capture.published) == expected_feature(f.published)
                        && observed(lane.capture.held) == expected_feature(f.held),
                    "chronological feature publication",
                )?;
                let exact_target = f.held.map_or([0.; 12], |(_, _, db)| {
                    db.map(|v| (std::f64::consts::LN_10 * v / 20.).exp_m1())
                });
                ensure(
                    exact_target.map(f64::to_bits) == lane.capture.target.map(f64::to_bits),
                    "chronological held target",
                )?;
                let fade = affected && (detection..detection + 240).contains(&t);
                let live = wet.is_some() && !fade;
                commits[j] += u64::from(live || (affected && t == detection));
                let check = |ok: bool, op: &str| -> Result<()> {
                    if ok {
                        Ok(())
                    } else {
                        Err(format!("{label} host {host_tick} lane {j}: {op}").into())
                    }
                };
                check(
                    lane.physical == commits[j] && lane.electrical_commits == commits[j],
                    "same-call commit / physical replay",
                )?;
                check(
                    lane.invalidations == u64::from(damaged == Some(j) && host_tick >= detection),
                    "single invalidation",
                )?;
                check(
                    lane.fault
                        == if affected && t == detection {
                            Some(1)
                        } else {
                            None
                        },
                    "phase fault ownership",
                )?;
                if live || affected && t == detection {
                    check(
                        lane.m5.to_bits() == path.rows[age][11].to_bits(),
                        "original M5",
                    )?;
                    check(
                        lane.q
                            == [
                                path.rows[age][25],
                                path.rows[age][26],
                                path.rows[age][27],
                                path.delivery[age][3],
                            ],
                        "four electrical returns",
                    )?;
                }
                let schedule = if affected { &injured } else { &ordinary };
                if let Some(k) = schedule.partition_point(|r| r.0 <= t).checked_sub(1) {
                    let (_, owner, target) = schedule[k];
                    if !fade && live && owner.is_some() {
                        for (order, (actual, expected)) in
                            lane.capture.target.iter().zip(target).enumerate()
                        {
                            check(
                                (actual - expected).abs() <= 2e-11,
                                "full-window published coefficient",
                            )?;
                            if actual.to_bits() != expected.to_bits() && first_feature.is_none() {
                                first_feature = Some(
                                    json!({"tick":host_tick,"lane":j,"order":order+1,"actual":actual,"expected":expected}),
                                );
                            }
                        }
                    }
                }
                let expected = if live {
                    let w = wet.unwrap();
                    let math_wet =
                        full[usize::from(affected)][t].ok_or("full-window wet missing")?;
                    worst = worst.max((value.normalized - math_wet).abs());
                    check(worst <= 2e-11, "full-window normalized wet")?;
                    check(
                        value.normalized.to_bits() == w.to_bits()
                            && value.signed.to_bits() == (gain(j, t) * w).to_bits(),
                        "chronological normalized and signed wet",
                    )?;
                    check(
                        (value.normalized - w).abs() <= 2e-11,
                        "independent normalized wet",
                    )?;
                    check(
                        value.signed.to_bits() == (gain(j, t) * value.normalized).to_bits(),
                        "signed gain",
                    )?;
                    check(
                        value.product.to_bits() == (envelope(t) * value.signed).to_bits(),
                        "signed product",
                    )?;
                    [envelope(t), envelope(t) * (gain(j, t) * w)]
                } else if fade {
                    let s = (239 - (t - detection)) as f64 / 240.;
                    preceding[j].map(|x| s * x)
                } else {
                    [0.; 2]
                };
                if !fade {
                    preceding[j] = expected;
                }
                let mix = (1. - host.character * expected[0]) * host.direct[j]
                    + host.character * expected[1];
                check(value.energy == expected[0], "emitted energy")?;
                let same_input = (1. - host.character * value.energy) * host.direct[j]
                    + host.character * value.product;
                check(
                    same_input.to_bits() == value.mix.to_bits()
                        && (same_input as f32).to_bits() == value.sample.to_bits(),
                    "actual Character mix",
                )?;
                if fade && t == detection + 239 {
                    preceding[j] = [0.; 2];
                }
                let equal = [
                    value.product.to_bits() == expected[1].to_bits(),
                    value.mix.to_bits() == mix.to_bits(),
                    value.sample.to_bits() == (mix as f32).to_bits(),
                    lane.cache.map(f64::to_bits) == preceding[j].map(f64::to_bits),
                ];
                for (n, ok) in mismatches.iter_mut().zip(equal) {
                    *n += u64::from(!ok);
                }
                if !equal.into_iter().all(|v| v) && first.is_none() {
                    first = Some(
                        json!({"host":host_tick,"lane":j,"expected_product":expected[1],"actual_product":value.product,
        "expected_wet":wet,"actual_wet":value.normalized,"expected_mix":mix,"actual_mix":value.mix,"matches":equal}),
                    );
                }
                let math_pair = if live {
                    [
                        envelope(t),
                        envelope(t) * (gain(j, t) * full[usize::from(affected)][t].unwrap()),
                    ]
                } else if fade {
                    full_preceding[j].map(|x| (239 - (t - detection)) as f64 / 240. * x)
                } else {
                    [0.; 2]
                };
                let math_mix = (1. - host.character * math_pair[0]) * host.direct[j]
                    + host.character * math_pair[1];
                if !fade {
                    full_preceding[j] = math_pair;
                } else if t == detection + 239 {
                    full_preceding[j] = [0.; 2];
                }
                for (count, equal) in full_counts.iter_mut().zip([
                    value.product.to_bits() == math_pair[1].to_bits(),
                    value.mix.to_bits() == math_mix.to_bits(),
                    value.sample.to_bits() == (math_mix as f32).to_bits(),
                    lane.cache.map(f64::to_bits) == full_preceding[j].map(f64::to_bits),
                ]) {
                    *count += u64::from(!equal);
                }
                if j == 0 && host_tick == 4383 {
                    check(
                        value.product.to_bits() == 0x3f70a9cecf9980ec
                            && math_mix.to_bits() == 0x3f70a9cecf9980e8,
                        "tick 4383 word witness",
                    )?;
                }
                samples.update(value.sample.to_le_bytes());
            }
        }
        ensure(
            first_feature.as_ref().is_some_and(|f| {
                f["tick"] == 2639
                    && f["actual"] == -0.024175191640555926
                    && f["expected"] == -0.024175191640555482
            }),
            "tick 2639 projection witness",
        )?;
        ensure(full_counts[2] == 0, "full-window binary32 regression")?;
        results.push(json!({"case":label,"ticks":N,"commits":commits,"full_window_product_mix_f32_cache":full_counts,"max_wet_error":worst,"mismatches_product_mix_f32_cache":mismatches,"first_divergence":first,"first_feature_difference":first_feature,"emitted_sha256":format!("{:x}",samples.finalize())}));
    }
    crate::evidence::atomic(&out.join("joined.json"), &json!(results))?;
    ensure(
        results.iter().all(|r| r["first_divergence"].is_null()),
        "production signed-output word equivalence (see joined.json)",
    )?;
    Ok(results.into())
}
