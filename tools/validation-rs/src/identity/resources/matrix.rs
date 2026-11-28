//! Callback observations. Each worker owns one independent stream and its
//! timer. Concurrent rate workers request interactive QoS on Darwin.
use super::*;
use std::{
    fs::File,
    io::{BufWriter, Write},
};

const ACTIVITIES: [&str; 6] = [
    "idle",
    "active",
    "moving",
    "replacement",
    "silent-banks",
    "subnormal-banks",
];
pub const RATES: [u32; 7] = [32000, 44100, 48000, 88200, 96000, 176400, 192000];
pub const BLOCKS: [usize; 10] = [1, 16, 17, 32, 64, 127, 256, 1024, 4097, 8193];
pub const CELLS: usize = RATES.len() * BLOCKS.len() * ACTIVITIES.len();
fn scheduled(t: u64, rate: f64, hop: u64, activity: &str) -> Host {
    if activity == "idle" {
        return Host::default();
    }
    let period = rate as u64 / 2;
    let generation = if activity == "replacement" {
        t / period
    } else {
        0
    };
    let origin = generation * period;
    let age = t - origin;
    let mut host = frame(t, origin, generation, rate, hop);
    if activity == "moving" {
        for (j, f) in host.lanes.iter_mut().enumerate() {
            f.hz = 196.
                * (35. * (std::f64::consts::TAU * 5. * t as f64 / rate + j as f64).sin() / 1200.)
                    .exp2();
        }
    } else if activity == "replacement" {
        let token = Token {
            generation,
            serial: 2,
        };
        let pick = 20 * hop;
        let launch = 22 * hop - 1;
        for (j, f) in host.lanes.iter_mut().enumerate() {
            if age >= pick
                && let Some(s) = &mut f.support
            {
                s.owner = token;
            }
            if age == pick {
                f.events.gesture = Gesture::Change(token);
            }
            if age == launch {
                f.events.confirm = Some((token, t + 1));
                f.events.dispose = Some(1);
                f.energy = 0.;
            }
            let stagger = if generation.is_multiple_of(2) {
                0
            } else {
                j as u64
            };
            if age == launch + stagger {
                f.energy = 0.;
                f.events.launch = Some((token, 2));
            }
            if age == 30 * hop && j as u64 == generation % 2 {
                f.signed_gain = f64::INFINITY;
            }
        }
    }
    host
}

fn cell(dir: &Path, rate: u32, b: usize, activity: &str) -> Result<Value> {
    let fs = f64::from(rate);
    let mut stream = Stereo::prepare(fs).unwrap();
    let hop = stream.prepared.a2_hop as u64;
    let banks = activity.ends_with("-banks");
    let subnormal = activity == "subnormal-banks";
    let seed = if subnormal {
        f64::MIN_POSITIVE * 0.25
    } else {
        0.
    };
    let mut input = vec![Host::default(); b];
    let mut output = vec![[0.; 2]; b];
    if !banks {
        for t in 0..rate as u64 / 4 {
            stream
                .tick(&scheduled(t, fs, hop, activity))
                .map_err(|v| format!("warmup {v}"))?;
        }
    }
    if matches!(activity, "active" | "moving") {
        ensure(
            stream
                .lanes
                .iter()
                .all(|l| l.physical > 0 && l.capture.published.is_some()),
            "active capture setup",
        )?;
    }
    let mut seen = false;
    let mut counter = stream.clock.tick;
    let mut raw = BufWriter::new(File::create(
        dir.join(format!("{rate}-{b}-{activity}.misses.le")),
    )?);
    let mut histogram = vec![0u64; 100001];
    let bin = 10 * b as u64;
    let mut sum = 0u128;
    let mut n = 0u64;
    let mut worst = 0;
    let mut worst_tick = 0;
    let mut misses = 0;
    let mut cpu_ids = std::collections::BTreeMap::new();
    let deadline = 1e9 * b as f64 / fs;
    let mut overhead = Vec::with_capacity(1001);
    for _ in 0..1001 {
        let s = Instant::now();
        black_box(());
        overhead.push(s.elapsed().as_nanos());
    }
    overhead.sort_unstable();
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(60) {
        if !banks {
            for (i, f) in input.iter_mut().enumerate() {
                *f = scheduled(counter + i as u64, fs, hop, activity);
            }
        }
        let mark = Instant::now();
        if banks {
            for i in 0..b {
                if (counter + i as u64).is_multiple_of(128) {
                    for lane in &mut stream.lanes {
                        lane.seed_electrical_tail(black_box(seed));
                    }
                }
                let wet =
                    black_box(stream.passive_tick()).map_err(|v| format!("bank timing {v}"))?;
                seen |= wet[0].is_subnormal();
            }
        } else {
            black_box(&mut stream)
                .process(black_box(&input), black_box(&mut output))
                .map_err(|v| format!("callback {v}"))?;
        }
        let ns = mark.elapsed().as_nanos() as u64;
        n += 1;
        sum += u128::from(ns);
        if ns > worst {
            worst = ns;
            worst_tick = counter;
        }
        histogram[(ns / bin).min(100000) as usize] += 1;
        if ns as f64 >= deadline {
            misses += 1;
            for x in [counter, ns] {
                raw.write_all(&x.to_le_bytes())?;
            }
        }
        if n.is_multiple_of(1024)
            && let Some(cpu) = cpu()
        {
            *cpu_ids.entry(cpu).or_insert(0u64) += 1;
        }
        counter += b as u64;
    }
    let elapsed = start.elapsed().as_secs_f64();
    raw.flush()?;
    ensure(!banks || seen == subnormal, "timed subnormal operand")?;
    let quantile = |p: f64| {
        let target = (p * n as f64).ceil() as u64;
        let mut run = 0;
        let index = histogram
            .iter()
            .position(|x| {
                run += x;
                run >= target
            })
            .unwrap();
        if index == 100000 {
            worst
        } else {
            ((index as u64 + 1) * bin - 1).min(worst)
        }
    };
    Ok(
        json!({"rate":rate,"block":b,"activity":activity,"elapsed_seconds":elapsed,"callbacks":n,"samples":n*b as u64,"p50_ns":quantile(0.5),
        "p99_ns":quantile(0.99),"p999_ns":quantile(0.999),"percentile_upper_bin_ns":bin,"max_ns":worst,"max_at_host_tick":worst_tick,
        "deadline_ns":deadline,"misses":misses,"timer_median_ns":overhead[500],"mean_cpu_fraction":sum as f64/(n as f64*deadline),
        "sampled_cpu_ids":cpu_ids,"subnormal_output":seen,"faults":stream.lanes.each_ref().map(|l|l.invalidations)}),
    )
}
pub(super) fn run(dir: &Path) -> Result<Value> {
    let rows = std::thread::scope(|scope| -> Result<Vec<Value>> {
        let tasks = RATES.map(|rate| {
            scope.spawn(move || -> std::result::Result<Vec<Value>, String> {
                #[cfg(target_os = "macos")]
                // SAFETY: public Darwin API sets QoS only on this worker.
                if unsafe { pthread_set_qos_class_self_np(0x21, 0) } != 0 {
                    return Err("performance QoS request".into());
                }
                let mut results = Vec::new();
                for b in BLOCKS {
                    for a in ACTIVITIES {
                        results.push(cell(dir, rate, b, a).map_err(|e| e.to_string())?);
                        evidence::atomic(&dir.join(format!("timing-{rate}.json")), &json!(results))
                            .map_err(|e| e.to_string())?;
                    }
                }
                Ok(results)
            })
        });
        let mut rows = Vec::new();
        for t in tasks {
            rows.extend(t.join().map_err(|_| "timing worker panic")??);
        }
        Ok(rows)
    })?;
    ensure(rows.len() == CELLS, "rate/block/activity timing inventory")?;
    evidence::atomic(&dir.join("timing.json"), &json!(rows))?;
    for pair in rows.as_chunks::<{ ACTIVITIES.len() }>().0 {
        ensure(
            pair[5]["p50_ns"].as_u64().unwrap() <= 2 * pair[4]["p50_ns"].as_u64().unwrap(),
            "timed active subnormal ratio",
        )?;
    }
    for r in &rows {
        let fs = r["rate"].as_u64().unwrap();
        let b = r["block"].as_u64().unwrap();
        let cpu = r["mean_cpu_fraction"].as_f64().unwrap();
        ensure(r["misses"] == 0, "unattributed callback deadline misses")?;
        if b >= 16 {
            ensure(
                r["p999_ns"].as_f64().unwrap() < 0.5 * r["deadline_ns"].as_f64().unwrap(),
                "p99.9 deadline",
            )?;
        }
        if b == 64 && [48000, 192000].contains(&fs) {
            ensure(cpu < if fs == 48000 { 0.1 } else { 0.2 }, "mean stereo CPU")?;
        }
    }
    Ok(rows.into())
}
