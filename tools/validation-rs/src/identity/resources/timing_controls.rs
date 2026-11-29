//! Coherent input substitutions go through the same strict dependent reader
//! used for receipt reinspection. All fixture files live in a temporary run.
use super::distribution::*;
use super::matrix::{PROBE, STRESS, StressEvents};
use super::*;

fn example(rate: u32, b: usize, a: &str, calls: u64, elapsed: u64, first: u64) -> Result<Row> {
    let h = Histogram::from([(100, calls)]);
    let s = summarize(&h, b, rate)?;
    Ok(Row {
        rate,
        block: b,
        activity: a.into(),
        scope: None,
        collision_samples: Vec::new(),
        collision_histograms: if a == "collision" {
            super::collisions::NAMES
                .into_iter()
                .chain(["late signed fault / FIR"])
                .map(|n| (n.to_owned(), Histogram::from([(100, 1)])))
                .collect()
        } else {
            Default::default()
        },
        histogram: h,
        first_tick: first,
        end_tick: first + calls * b as u64,
        clock_span_ns: [
            0,
            if a == "stress" {
                600_000_000_000
            } else {
                elapsed
            },
        ],
        max_at_tick: first,
        elapsed_ns: elapsed,
        outside_ns: elapsed - s.wall_ns,
        summary: s,
        empty_bracket_ns: 0,
        instrumentation_ns: 500,
        sampled_cores: [(4, calls)].into(),
        subnormal_output: false,
    })
}
fn inspect(dir: &Path, suite: &str, report: &Value) -> Result<()> {
    let file = if suite == "i1-production-probe" {
        "probe.json"
    } else {
        "stress.json"
    };
    evidence::atomic(&dir.join(file), report)?;
    let payload = json!({"suite":suite,"run_id":"run-checks","results":report});
    crate::publication::dependent(&serde_json::to_vec(&payload)?, suite, "run-checks", dir)?;
    Ok(())
}
fn reject(res: Result<()>, required: &str) -> Result<()> {
    ensure(
        res.err().is_some_and(|e| e.to_string() == required),
        &format!("timing control escaped {required}"),
    )
}

pub(in crate::identity) fn run() -> Result<Value> {
    let scratch = tempfile::tempdir()?;
    let dir = scratch.path();
    evidence::atomic(
        &dir.join("timing-environment.json"),
        &json!({"workers":1,"profile":"release","cpu_clock":"CLOCK_THREAD_CPUTIME_ID",
        "qos":"fixture","wall_clock":"fixture","rustc":"fixture","os":"fixture","hardware":"fixture","load":"fixture"}),
    )?;
    let suite = "i1-production-probe";
    let rows = PROBE
        .into_iter()
        .map(|(r, b, a)| example(r, b, a, 1000, 3_000_000_000, u64::from(r) / 4))
        .collect::<Result<Vec<_>>>()?;
    for row in &rows {
        evidence::atomic(&dir.join(row.filename()), &json!([]))?;
    }
    inspect(dir, suite, &json!(rows))?;
    let mut receipts = Vec::new();
    for (idx, ns, label) in [
        (0, 50_000, "p99.9 deadline"),
        (4, 80_000, "mean stereo CPU"),
        (0, 100_000, "deadline records versus histogram"),
    ] {
        let mut altered = json!(rows);
        let row = &rows[idx];
        let h = Histogram::from([(ns, 1000)]);
        let s = summarize(&h, row.block, row.rate)?;
        altered[idx]["histogram"] = json!(h);
        altered[idx]["outside_ns"] = json!(row.elapsed_ns - s.wall_ns);
        altered[idx]["summary"] = json!(s);
        reject(inspect(dir, suite, &altered), label)?;
        receipts.push(label);
    }
    let mut changed = json!(rows);
    changed[0]["histogram"]["100"] = json!(999);
    reject(
        inspect(dir, suite, &changed),
        "reconstructed callback distribution",
    )?;
    receipts.push("reconstructed callback distribution");
    let row = &rows[2];
    let ns = 6000;
    let h = Histogram::from([(100, 999), (ns, 1)]);
    let s = summarize(&h, row.block, row.rate)?;
    let mut report = json!(rows);
    report[2]["summary"] = json!(s);
    report[2]["histogram"] = json!(h);
    report[2]["outside_ns"] = json!(row.elapsed_ns - s.wall_ns);
    let mut m = Miss {
        tick: row.first_tick,
        block: 1,
        rate: row.rate,
        workload: row.activity.clone(),
        wall_ns: ns,
        deadline_ns: s.deadline_ns,
        cpu_resolution_ns: Some(1000),
        wall_start_ns: 1,
        thread_start_ns: Some(100000),
        thread_end_ns: Some(106000),
        core_before: Some(4),
        core_after: Some(4),
        disposition: "off-thread interval".into(),
        context: Context::default(),
    };
    evidence::atomic(&dir.join(row.filename()), &json!([m]))?;
    reject(
        inspect(dir, suite, &report),
        "unsupported deadline attribution",
    )?;
    receipts.push("unsupported deadline attribution");
    m.disposition = "unresolved".into();
    evidence::atomic(&dir.join(row.filename()), &json!([m]))?;
    reject(
        inspect(dir, suite, &report),
        "unattributed callback deadline misses",
    )?;
    let cycles = 1000;
    let mut t = 0;
    let rows = STRESS
        .into_iter()
        .map(|b| {
            let mut row = example(48000, b, "stress", cycles, 120_000_000_000, t)?;
            row.end_tick = (cycles - 1) * STRESS.iter().sum::<usize>() as u64 + t + b as u64;
            t += b as u64;
            Ok(row)
        })
        .collect::<Result<Vec<_>>>()?;
    for r in &rows {
        evidence::atomic(&dir.join(r.filename()), &json!([]))?;
    }
    let samples = cycles * t;
    let mut stress = json!({"elapsed_ns":600_000_000_000u64,"blocks":5*cycles,"samples":samples,"heap":[0,0,0],"events":StressEvents::expected(samples),"rows":rows});
    inspect(dir, "i1-production-stress", &stress)?;
    let b1 = &rows[3];
    let peak = 22_000;
    let h = Histogram::from([(100, cycles - 1), (peak, 1)]);
    let summary = summarize(&h, 1, 48000)?;
    let report = &mut stress["rows"][3];
    report["histogram"] = json!(h);
    report["summary"] = json!(summary);
    report["outside_ns"] = json!(b1.elapsed_ns - summary.wall_ns);
    let mut record = json!([Miss {
        tick: 208,
        block: 1,
        rate: 48000,
        workload: "stress".into(),
        wall_ns: peak,
        deadline_ns: summary.deadline_ns,
        wall_start_ns: 100000,
        cpu_resolution_ns: Some(42),
        thread_start_ns: Some(5000),
        thread_end_ns: Some(6000),
        core_before: Some(4),
        core_after: Some(4),
        disposition: "off-thread interval".into(),
        context: Context::default(),
    }]);
    let path = dir.join(b1.filename());
    evidence::atomic(&path, &record)?;
    inspect(dir, "i1-production-stress", &stress)?;
    for (patch, label) in [
        (
            json!({"active":255,"closed":255,"replacement":255,"reset":true}),
            "callback lane mask domain",
        ),
        (
            json!({"active":1,"trial":2}),
            "replayed callback event context",
        ),
        (
            json!({"reset":true,"a1_fir":true}),
            "replayed callback event context",
        ),
        (
            json!({"fault":2,"launch":1}),
            "replayed callback event context",
        ),
    ] {
        let mut changed = record.clone();
        changed[0]["context"]
            .as_object_mut()
            .unwrap()
            .extend(patch.as_object().unwrap().clone());
        evidence::atomic(&path, &changed)?;
        reject(inspect(dir, "i1-production-stress", &stress), label)?;
        receipts.push(label);
    }
    // Apply the approved policy to the same complete mixed-block witness.
    let env_path = dir.join("timing-environment.json");
    let mut env = evidence::strict(&std::fs::read(&env_path)?)?;
    env["policy"] = json!(super::matrix::POLICY);
    evidence::atomic(&env_path, &env)?;
    for (row, block) in stress["rows"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .zip(STRESS)
    {
        row["scope"] = json!(super::matrix::scope(block));
    }
    record[0]["thread_end_ns"] = json!(27000);
    record[0]["disposition"] = json!("unresolved");
    evidence::atomic(&path, &record)?;
    inspect(dir, "i1-production-stress", &stress)?;
    let mut disjoint = stress.clone();
    disjoint["rows"][0]["clock_span_ns"] = json!([600_000_000_001u64, 1_200_000_000_001u64]);
    reject(
        inspect(dir, "i1-production-stress", &disjoint),
        "shared stress clock interval",
    )?;
    // A high wall duration with an inconclusive CPU bracket in the mandatory
    // B=17 slot must fail even alongside a correctly reported diagnostic miss.
    let mut mandatory: Miss = serde_json::from_value(record[0].clone())?;
    mandatory.tick = 191;
    mandatory.block = 17;
    mandatory.wall_ns = 400_000;
    mandatory.thread_end_ns = None;
    let bins = Histogram::from([(100, cycles - 1), (mandatory.wall_ns, 1)]);
    let summary = summarize(&bins, 17, 48000)?;
    mandatory.deadline_ns = summary.deadline_ns;
    super::matrix::contexts(
        48000,
        "stress",
        std::iter::once(&mut mandatory),
        super::matrix::ContextUse::Record,
    )?;
    let mut mixed = stress.clone();
    mixed["rows"][2]["histogram"] = json!(bins);
    mixed["rows"][2]["summary"] = json!(summary);
    mixed["rows"][2]["outside_ns"] = json!(rows[2].elapsed_ns - summary.wall_ns);
    let mandatory_path = dir.join(rows[2].filename());
    evidence::atomic(&mandatory_path, &json!([mandatory]))?;
    reject(
        inspect(dir, "i1-production-stress", &mixed),
        "mandatory timing failure: 48000/17/stress unattributed callback deadline misses",
    )?;
    evidence::atomic(&mandatory_path, &json!([]))?;
    let mut wrong = stress.clone();
    wrong["rows"][0]["scope"] = json!("diagnostic");
    reject(
        inspect(dir, "i1-production-stress", &wrong),
        "actual callback timing scope",
    )?;
    wrong = stress.clone();
    wrong["rows"][0]["block"] = json!(1);
    reject(
        inspect(dir, "i1-production-stress", &wrong),
        "rate/block/activity timing inventory",
    )?;
    evidence::atomic(&path, &json!([]))?;
    reject(
        inspect(dir, "i1-production-stress", &stress),
        "deadline records versus histogram",
    )?;
    let mut ontime = record.clone();
    ontime[0]["disposition"] = json!("on-time");
    evidence::atomic(&path, &ontime)?;
    reject(
        inspect(dir, "i1-production-stress", &stress),
        "unsupported deadline attribution",
    )?;
    env["policy"] = json!("other");
    evidence::atomic(&env_path, &env)?;
    reject(
        inspect(dir, "i1-production-stress", &stress),
        "timing policy identity",
    )?;
    env["policy"] = json!(super::matrix::POLICY);
    evidence::atomic(&env_path, &env)?;
    record[0]["tick"] = json!(209);
    evidence::atomic(&path, &record)?;
    reject(
        inspect(dir, "i1-production-stress", &stress),
        "stress miss block position",
    )?;
    receipts.push("stress miss block position");
    stress["events"]["replacements"] = json!(0);
    reject(
        inspect(dir, "i1-production-stress", &stress),
        "stress event inventory",
    )?;
    receipts.push("stress event inventory");
    Ok(json!(receipts))
}
