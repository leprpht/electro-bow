//! Callback observations. Each worker owns one independent stream and its
//! timer. Concurrent rate workers request interactive QoS on Darwin.
use super::distribution::*;
use super::*;
use std::collections::BTreeMap;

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
    if activity == "collision" {
        return collisions::host(t);
    }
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
            serial: 2 * generation + 2,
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

pub(super) const PROBE: [(u32, usize, &str); 6] = [
    (176400, 17, "moving"),
    (192000, 17, "moving"),
    (192000, 1, "active"),
    (192000, 1, "replacement"),
    (192000, 64, "moving"),
    (192000, 1, "collision"),
];
pub(super) const STRESS: [usize; 5] = [64, 127, 17, 1, 8193];

pub(super) const POLICY: &str = "I1-09.3-actual-host-B16";
pub(super) fn scope(block: usize) -> &'static str {
    if block >= 16 {
        "mandatory"
    } else {
        "diagnostic"
    }
}
fn probe_inventory() -> Vec<(u32, usize, &'static str)> {
    PROBE
        .into_iter()
        .chain((2..=16).map(|b| (192000, b, "collision")))
        .collect()
}
fn environment(dir: &Path) -> Result<()> {
    #[cfg(target_os = "macos")]
    // SAFETY: Darwin applies QoS to the calling worker.
    ensure(
        unsafe { pthread_set_qos_class_self_np(0x21, 0) } == 0,
        "interactive QoS",
    )?;
    let command = |p: &str, args: &[&str]| {
        std::process::Command::new(p)
            .args(args)
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
    };
    #[cfg(target_arch = "aarch64")]
    let fpcr = {
        let v: u64;
        unsafe {
            std::arch::asm!("mrs {v}, fpcr",v=out(reg)v,options(nomem,nostack,preserves_flags))
        };
        Some(v)
    };
    #[cfg(not(target_arch = "aarch64"))]
    let fpcr: Option<u64> = None;
    let mut load: Vec<_> = command("ps", &["-A", "-o", "%cpu=,comm="])
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let (pct, cmd) = l.trim().split_once(char::is_whitespace)?;
            Some((
                pct.parse::<f64>().ok()?,
                Path::new(cmd.trim())
                    .file_name()?
                    .to_string_lossy()
                    .into_owned(),
            ))
        })
        .collect();
    load.sort_by(|a, b| b.0.total_cmp(&a.0));
    load.truncate(5);
    evidence::atomic(
        &dir.join("timing-environment.json"),
        &json!({"policy": POLICY,"workers":1,"qos":if cfg!(target_os="macos"){"user-interactive"}else{"host default"},
        "os":command("uname",&["-a"]),"top_processes_by_cpu":load,"hardware":command("sysctl",&["-n","machdep.cpu.brand_string"]),"load":command("uptime",&[]),
        "rustc":env!("VALIDATION_RUSTC"),"profile":env!("VALIDATION_PROFILE"),"fpcr":fpcr,"wall_clock":if cfg!(target_os="macos"){"CLOCK_UPTIME_RAW ns"}else{"std::time::Instant"},"cpu_resolution_ns":cpu_resolution(),"cpu_clock":"CLOCK_THREAD_CPUTIME_ID"}),
    )
}

struct Batch {
    row: Row,
    misses: Vec<Miss>,
    cpu_resolution: Option<u64>,
}
impl Batch {
    fn new(rate: u32, block: usize, a: &str, first_tick: u64) -> Self {
        let mut inner = [0; 1001];
        let mut outer = [0; 1001];
        for (i, o) in inner.iter_mut().zip(&mut outer) {
            let start = Instant::now();
            black_box(cpu());
            black_box(thread_ns());
            let mark = wall_ns();
            black_box(());
            *i = wall_ns() - mark;
            black_box(thread_ns());
            black_box(cpu());
            *o = start.elapsed().as_nanos() as u64;
        }
        inner.sort_unstable();
        outer.sort_unstable();
        Self {
            row: Row {
                rate,
                block,
                activity: a.into(),
                scope: Some(scope(block).into()),
                collision_samples: Vec::new(),
                first_tick,
                histogram: Histogram::new(),
                collision_histograms: BTreeMap::new(),
                elapsed_ns: 0,
                outside_ns: 0,
                summary: Summary::default(),
                end_tick: first_tick,
                clock_span_ns: [0; 2],
                max_at_tick: first_tick,
                subnormal_output: false,
                empty_bracket_ns: inner[500],
                instrumentation_ns: outer[500],
                sampled_cores: BTreeMap::new(),
            },
            misses: Vec::new(),
            cpu_resolution: cpu_resolution(),
        }
    }
    fn observe(&mut self, t: u64, call: impl FnOnce() -> Result<()>) -> Result<u64> {
        let before = cpu();
        let thread_start = thread_ns();
        let mark = wall_ns();
        let result = call();
        let wall_ns = wall_ns() - mark;
        let thread_end = thread_ns();
        let after = cpu();
        result?;
        let row = &mut self.row;
        if row
            .histogram
            .last_key_value()
            .is_none_or(|(&max, _)| wall_ns > max)
        {
            row.max_at_tick = t;
        }
        *row.histogram.entry(wall_ns).or_default() += 1;
        if let Some(id) = after {
            *row.sampled_cores.entry(id).or_default() += 1;
        }
        let deadline = 1e9 * row.block as f64 / f64::from(row.rate);
        if wall_ns as f64 >= deadline {
            let mut m = Miss {
                tick: t,
                rate: row.rate,
                block: row.block,
                workload: row.activity.clone(),
                deadline_ns: deadline,
                wall_ns,
                wall_start_ns: mark,
                cpu_resolution_ns: self.cpu_resolution,
                thread_start_ns: thread_start,
                thread_end_ns: thread_end,
                core_before: before,
                core_after: after,
                disposition: String::new(),
                context: Context::default(),
            };
            m.disposition = m.attribution().into();
            self.misses.push(m);
        }
        Ok(wall_ns)
    }
    fn finish(&mut self, dir: &Path) -> Result<()> {
        self.row.summary = summarize(&self.row.histogram, self.row.block, self.row.rate)?;
        self.row.outside_ns = self
            .row
            .elapsed_ns
            .checked_sub(self.row.summary.wall_ns)
            .ok_or("elapsed callback sum")?;
        evidence::atomic(&dir.join(self.row.filename()), &json!(self.misses))
    }
}

fn host(t: u64, fs: f64, hop: u64, a: &str) -> Host {
    if a == "stress" {
        stress_frame(t)
    } else {
        scheduled(t, fs, hop, a)
    }
}
fn passive(s: &mut Stereo, t: u64, subnormal: bool) -> Result<bool> {
    let seed = if subnormal {
        f64::MIN_POSITIVE * 0.25
    } else {
        0.
    };
    if t.is_multiple_of(128) {
        for l in &mut s.lanes {
            l.seed_electrical_tail(black_box(seed));
        }
    }
    let wet = black_box(s.passive_tick()).map_err(|v| format!("passive tick {v}"))?;
    Ok(wet[0].is_subnormal())
}

// Reconstruct actual per-sample lane observations for missed callbacks on a
// fresh stream, after measurement. The timed production callback has no logger.
#[derive(Clone, Copy)]
pub(super) enum ContextUse {
    Record,
    Verify,
}

pub(super) fn contexts(
    rate: u32,
    a: &str,
    misses: impl Iterator<Item = impl std::borrow::BorrowMut<Miss>>,
    usage: ContextUse,
) -> Result<()> {
    let mut stream = Stereo::prepare(f64::from(rate)).unwrap();
    let hop = stream.prepared.a2_hop as u64;
    let mut t = 0;
    let banks = a.ends_with("-banks");
    for mut record in misses {
        let m = record.borrow_mut();
        let end = m.tick.checked_add(m.block as u64).ok_or("miss end tick")?;
        ensure(t <= m.tick, "overlapping deadline records")?;
        let mut expected = Context::default();
        while t < end {
            let observed = t >= m.tick;
            let mut closed = 0;
            let mut trial = 0;
            if banks {
                if observed {
                    for (lane, state) in stream.lanes.iter().enumerate() {
                        if state.monitor.timing_position().1 >= 0 {
                            trial |= 1 << lane;
                        }
                    }
                }
                passive(&mut stream, t, a == "subnormal-banks")?;
                if observed {
                    expected.active = 3;
                    for (lane, state) in stream.lanes.iter().enumerate() {
                        if state.monitor.timing_position().0 == 0 {
                            closed |= 1 << lane;
                        }
                    }
                }
            } else {
                let h = host(t, f64::from(rate), hop, a);
                stream
                    .tick(&h)
                    .map_err(|s| format!("miss context tick {t} site {s}"))?;
                if observed {
                    let c = &mut expected;
                    let age = t - stream.clock.origin + 1;
                    let hop_due = age.is_multiple_of(hop);
                    c.reset |= h.reset;
                    c.i1_fir |= age.is_multiple_of(stream.prepared.i1.decimation as u64);
                    c.a1_fir |= age.is_multiple_of(stream.prepared.a1.decimation as u64);
                    c.a2_hop |= hop_due;
                    for (j, l) in stream.lanes.iter().enumerate() {
                        let bit = 1 << j;
                        if l.fault.is_some() {
                            c.fault |= bit;
                        }
                        if l.capture.live.is_some() || l.fault.is_some() {
                            c.active |= bit;
                        }
                        if let Some(live) = l.capture.live {
                            if Some(live) == h.lanes[j].events.launch {
                                c.launch |= bit;
                                if live.1 > 1 {
                                    c.replacement |= bit;
                                }
                            }
                            if l.observation.closed {
                                closed |= bit;
                            }
                            if l.observation.trial >= 0 {
                                trial |= bit;
                            }
                        }
                    }
                    if hop_due {
                        c.close_with_a2 |= closed;
                    }
                }
            }
            if observed {
                let c = &mut expected;
                c.closed |= closed;
                c.trial |= trial;
                c.dual_close |= closed == 3;
                c.close_with_peer_trial |=
                    (closed == 1 && trial == 2) || (closed == 2 && trial == 1);
            }
            t += 1;
        }
        match usage {
            ContextUse::Record => m.context = expected,
            ContextUse::Verify => ensure(m.context == expected, "replayed callback event context")?,
        }
    }
    Ok(())
}

fn cell(dir: &Path, rate: u32, b: usize, a: &str, seconds: u64) -> Result<Row> {
    let fs = f64::from(rate);
    let banks = a.ends_with("-banks");
    let mut s = Stereo::prepare(fs).unwrap();
    let hop = s.prepared.a2_hop as u64;
    let mut input = vec![Host::default(); b];
    let mut output = vec![[0.; 2]; b];
    if !banks {
        for t in 0..u64::from(rate) / 4 {
            s.tick(&scheduled(t, fs, hop, a))
                .map_err(|e| format!("warmup {e}"))?;
        }
    }
    if matches!(a, "active" | "moving") {
        ensure(
            s.lanes
                .iter()
                .all(|l| l.physical > 0 && l.capture.published.is_some()),
            "active capture setup",
        )?;
    }
    let mut tick = s.clock.tick;
    let mut batch = Batch::new(rate, b, a, tick);
    let mut subnormal = false;
    let calendar = if a == "collision" {
        collisions::calendar()?
    } else {
        Vec::new()
    };
    #[cfg(target_os = "macos")]
    let trace = if seconds == 3 && b >= 16 {
        super::trace::start(dir, rate, b, a)?
    } else {
        None
    };
    let start = wall_ns();
    while wall_ns() - start < seconds * 1_000_000_000 {
        if !banks {
            for (i, h) in input.iter_mut().enumerate() {
                *h = scheduled(tick + i as u64, fs, hop, a);
            }
        }
        let wall = batch.observe(tick, || {
            if banks {
                for i in 0..b {
                    subnormal |= passive(&mut s, tick + i as u64, a == "subnormal-banks")?;
                }
            } else {
                black_box(&mut s)
                    .process(black_box(&input), black_box(&mut output))
                    .map_err(|e| format!("callback {e}"))?;
            }
            Ok(())
        })?;
        if !calendar.is_empty() {
            for t in tick..tick + b as u64 {
                if let Some(event) = calendar[(t % calendar.len() as u64) as usize] {
                    batch.row.collision_samples.push((t, wall));
                    *batch
                        .row
                        .collision_histograms
                        .entry(event.to_owned())
                        .or_default()
                        .entry(wall)
                        .or_default() += 1;
                }
            }
        }
        tick += b as u64;
    }
    let end = wall_ns();
    #[cfg(target_os = "macos")]
    if let Some(trace) = trace {
        trace.finish()?;
    }
    batch.row.clock_span_ns = [start, end];
    batch.row.elapsed_ns = end - start;
    batch.row.end_tick = if banks { tick } else { s.clock.tick };
    batch.row.subnormal_output = subnormal;
    contexts(rate, a, batch.misses.iter_mut(), ContextUse::Record)?;
    batch.finish(dir)?;
    Ok(batch.row)
}

pub fn probe(dir: &Path) -> Result<Value> {
    environment(dir)?;
    let rows = probe_inventory()
        .into_iter()
        .map(|(r, b, a)| cell(dir, r, b, a, 3))
        .collect::<Result<Vec<_>>>()?;
    let v = json!(rows);
    evidence::atomic(&dir.join("probe.json"), &v)?;
    Ok(v)
}
pub(super) fn run(dir: &Path) -> Result<Value> {
    environment(dir)?;
    let mut rows = Vec::with_capacity(CELLS);
    for r in RATES {
        for b in BLOCKS {
            for a in ACTIVITIES {
                rows.push(cell(dir, r, b, a, 60)?);
            }
        }
    }
    rows.push(cell(dir, 192000, 16, "collision", 60)?);
    let v = json!(rows);
    evidence::atomic(&dir.join("timing.json"), &v)?;
    Ok(v)
}

#[derive(Default, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct StressEvents {
    resets: u64,
    holds: u64,
    compatible: u64,
    changes: u64,
    launches: u64,
    replacements: u64,
    lift_lane_samples: u64,
    faults: [u64; 2],
    physical: [u64; 2],
}
impl StressEvents {
    fn commands(&mut self, h: &Host) {
        self.resets += u64::from(h.reset);
        for f in &h.lanes {
            self.holds += u64::from(matches!(f.events.gesture, Gesture::Hold));
            self.compatible += u64::from(matches!(f.events.gesture, Gesture::Compatible));
            self.changes += u64::from(matches!(f.events.gesture, Gesture::Change(_)));
            if let Some((_, epoch)) = f.events.launch {
                self.launches += 1;
                self.replacements += u64::from(epoch == 2);
            }
            self.lift_lane_samples += u64::from(f.force == 0.);
        }
    }
    pub(super) fn expected(n: u64) -> Self {
        let full = n / 24000;
        let tail = n % 24000;
        let occurrences = |at| full + u64::from(tail > at);
        let faults = occurrences(18000);
        let mut e = Self {
            resets: n.saturating_sub(1) / 24000,
            holds: 2 * occurrences(6000),
            compatible: 2 * occurrences(8400),
            changes: 2 * occurrences(12000),
            replacements: 2 * occurrences(12479),
            launches: 2 * (occurrences(479) + occurrences(12479)),
            lift_lane_samples: 2000 * full + 2 * tail.saturating_sub(15000).min(1000),
            faults: [faults.div_ceil(2), faults / 2],
            physical: [0; 2],
        };
        for (j, physical) in e.physical.iter_mut().enumerate() {
            let end = if full % 2 == j as u64 {
                tail.min(18001)
            } else {
                tail
            };
            let full_faults = if j == 0 { full.div_ceil(2) } else { full / 2 };
            *physical =
                full * (24000 - 479) - full_faults * (24000 - 18001) + end.saturating_sub(479);
        }
        e
    }
}

pub(super) fn stress(dir: &Path) -> Result<Value> {
    environment(dir)?;
    let mut s = Stereo::prepare(48000.).unwrap();
    let mut batches = STRESS.map(|b| Batch::new(48000, b, "stress", 0));
    let mut input = vec![Host::default(); 8193];
    let mut output = vec![[0.; 2]; 8193];
    let mut blocks = 0;
    let mut heap = [0; 3];
    let mut events = StressEvents::default();
    let start = wall_ns();
    let mut boundary = start;
    while boundary - start < 600_000_000_000 {
        let batch = &mut batches[blocks % 5];
        let len = batch.row.block;
        let tick = s.clock.tick;
        if blocks < 5 {
            batch.row.first_tick = tick;
        }
        for (i, h) in input[..len].iter_mut().enumerate() {
            *h = stress_frame(tick + i as u64);
            events.commands(h);
        }
        batch.observe(tick, || {
            let (res, counts) = measure(|| s.process(&input[..len], &mut output[..len]));
            for i in 0..3 {
                heap[i] += counts[i];
            }
            res.map_err(|v| format!("stress callback {v}").into())
        })?;
        let end = wall_ns();
        batch.row.end_tick = s.clock.tick;
        batch.row.elapsed_ns += end - boundary;
        boundary = end;
        blocks += 1;
    }
    // Allocator accounting must cover only the DSP call; observation records
    // and distributions belong to the validation workspace.
    events.faults = s.lanes.each_ref().map(|l| l.invalidations);
    events.physical = s.lanes.each_ref().map(|l| l.physical);
    let elapsed_ns = boundary - start;
    let mut records = batches
        .iter_mut()
        .flat_map(|b| &mut b.misses)
        .collect::<Vec<_>>();
    records.sort_by_key(|m| m.tick);
    contexts(48000, "stress", records.into_iter(), ContextUse::Record)?;
    for b in &mut batches {
        b.row.clock_span_ns = [start, boundary];
        b.finish(dir)?;
    }
    let v = json!({"elapsed_ns":elapsed_ns,"samples":s.clock.tick,"blocks":blocks,"events":events,"heap":heap,"rows":batches.map(|b|b.row)});
    evidence::atomic(&dir.join("stress.json"), &v)?;
    Ok(v)
}

pub(in crate::identity) fn validate(suite: &str, v: &Value, dir: &Path) -> Result<()> {
    let stress = suite == "i1-production-stress";
    let probe = suite == "i1-production-probe";
    let file = if stress {
        "stress.json"
    } else if probe {
        "probe.json"
    } else {
        "timing.json"
    };
    ensure(
        *v == evidence::strict(&std::fs::read(dir.join(file))?)?,
        "timing artifact identity",
    )?;
    let environment = evidence::strict(&std::fs::read(dir.join("timing-environment.json"))?)?;
    ensure(
        environment["workers"] == 1
            && environment["profile"] == "release"
            && environment["cpu_clock"] == "CLOCK_THREAD_CPUTIME_ID"
            && ["qos", "wall_clock", "rustc", "os", "hardware", "load"]
                .iter()
                .all(|&k| environment[k].as_str().is_some_and(|s| !s.is_empty())),
        "timing environment inventory",
    )?;
    let current = environment.get("policy").is_some();
    if current {
        ensure(environment["policy"] == POLICY, "timing policy identity")?;
    }
    let rows: Vec<Row> =
        serde_json::from_value(if stress { v["rows"].clone() } else { v.clone() })?;
    let inventory: Vec<_> = if stress {
        STRESS.map(|b| (48000, b, "stress")).to_vec()
    } else if probe {
        if current {
            probe_inventory()
        } else {
            PROBE.to_vec()
        }
    } else {
        RATES
            .into_iter()
            .flat_map(|r| {
                BLOCKS
                    .into_iter()
                    .flat_map(move |b| ACTIVITIES.map(|a| (r, b, a)))
            })
            .chain(current.then_some((192000, 16, "collision")))
            .collect()
    };
    ensure(
        rows.iter()
            .map(|r| (r.rate, r.block, r.activity.as_str()))
            .eq(inventory),
        "rate/block/activity timing inventory",
    )?;
    if stress {
        ensure(
            rows.iter()
                .all(|row| row.clock_span_ns == rows[0].clock_span_ns),
            "shared stress clock interval",
        )?;
        let blocks = v["blocks"].as_u64().ok_or("stress callbacks")?;
        let cycles = blocks / 5;
        let remainder = (blocks % 5) as usize;
        let cycle = STRESS.iter().sum::<usize>() as u64;
        let samples = cycles
            .checked_mul(cycle)
            .and_then(|n| n.checked_add(STRESS[..remainder].iter().sum::<usize>() as u64))
            .ok_or("stress sample overflow")?;
        let elapsed = v["elapsed_ns"].as_u64().ok_or("stress elapsed time")?;
        ensure(
            elapsed >= 600_000_000_000
                && rows.iter().map(|r| u128::from(r.elapsed_ns)).sum::<u128>()
                    == u128::from(elapsed)
                && v["samples"] == samples
                && v["heap"] == json!([0, 0, 0]),
            "stress duration, samples and heap",
        )?;
        // At least ten complete alternating pairs are required.
        ensure(
            (20 * 24000..=u64::MAX / 4).contains(&samples)
                && v["events"] == json!(StressEvents::expected(samples)),
            "stress event inventory",
        )?;
        for (i, row) in rows.iter().enumerate() {
            let first = STRESS[..i].iter().sum::<usize>() as u64;
            ensure(
                row.clock_span_ns[1].checked_sub(row.clock_span_ns[0]) == Some(elapsed)
                    && row.first_tick == first
                    && row.summary.callbacks == cycles + u64::from(i < remainder)
                    && row.end_tick
                        == (row.summary.callbacks - 1) * cycle + first + row.block as u64
                    && row.max_at_tick % cycle == first,
                "stress block inventory",
            )?;
        }
    } else {
        for row in &rows {
            ensure(
                row.elapsed_ns >= if probe { 3_000_000_000 } else { 60_000_000_000 }
                    && row.first_tick
                        == if row.activity.ends_with("-banks") {
                            0
                        } else {
                            u64::from(row.rate) / 4
                        },
                "cell duration and warmup",
            )?;
        }
    }
    let mut stress_misses = Vec::new();
    let mut failures = Vec::new();
    for row in &rows {
        ensure(
            row.scope.as_deref() == current.then(|| scope(row.block)),
            "actual callback timing scope",
        )?;
        let mut misses = row.grade(dir, current, &mut failures)?;
        if current && row.activity == "collision" {
            let calendar = collisions::calendar()?;
            let mut samples = row.collision_samples.iter();
            let mut hist = BTreeMap::<String, Histogram>::new();
            for tick in row.first_tick..row.end_tick {
                if let Some(name) = calendar[(tick % calendar.len() as u64) as usize] {
                    let &(observed, wall) = samples.next().ok_or("missing collision position")?;
                    ensure(observed == tick, "collision event position")?;
                    let start = tick - (tick - row.first_tick) % row.block as u64;
                    let missed = misses
                        .binary_search_by_key(&start, |m| m.tick)
                        .ok()
                        .map(|i| misses[i].wall_ns);
                    ensure(
                        missed == (wall as f64 >= row.summary.deadline_ns).then_some(wall),
                        "collision miss position",
                    )?;
                    *hist
                        .entry(name.into())
                        .or_default()
                        .entry(wall)
                        .or_default() += 1;
                }
            }
            ensure(
                samples.next().is_none() && hist == row.collision_histograms,
                "collision duration inventory",
            )?;
        } else {
            ensure(
                row.collision_samples.is_empty(),
                "unexpected collision positions",
            )?;
        }
        if stress {
            stress_misses.append(&mut misses);
        } else {
            contexts(
                row.rate,
                &row.activity,
                misses.iter_mut(),
                ContextUse::Verify,
            )?;
        }
    }
    if stress {
        stress_misses.sort_by_key(|m| m.tick);
        contexts(
            48000,
            "stress",
            stress_misses.iter_mut(),
            ContextUse::Verify,
        )?;
    }
    if !stress && !probe {
        for group in rows.as_chunks::<{ ACTIVITIES.len() }>().0 {
            ensure(
                group[5].summary.p50_ns <= group[4].summary.p50_ns.saturating_mul(2),
                "timed active subnormal ratio",
            )?;
        }
    }
    ensure(
        failures.is_empty(),
        &format!("mandatory timing failure: {}", failures.join(", ")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_stress_schedule_retains_both_physical_owners() {
        let mut stream = Stereo::prepare(48000.).unwrap();
        let mut actual = StressEvents::default();
        let mut blocks = 0;
        while stream.clock.tick < 4 * 24000 {
            let b = STRESS[blocks % STRESS.len()];
            let input: Vec<_> = (stream.clock.tick..stream.clock.tick + b as u64)
                .map(stress_frame)
                .collect();
            for h in &input {
                actual.commands(h);
            }
            let mut output = vec![[0.; 2]; b];
            let (done, heap) = measure(|| stream.process(&input, &mut output));
            done.unwrap();
            assert_eq!(&heap[..3], &[0; 3]);
            actual.faults = stream.lanes.each_ref().map(|l| l.invalidations);
            actual.physical = stream.lanes.each_ref().map(|l| l.physical);
            assert!(actual == StressEvents::expected(stream.clock.tick));
            blocks += 1;
        }
    }
}
