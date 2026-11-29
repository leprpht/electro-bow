//! Measure the complete loaded VST3 callback. The JUCE helper owns only the host boundary.
use super::*;
use crate::identity::resources::distribution::{Histogram, cpu_resolution, summarize};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufReader, Read, Seek, Write},
    process::{Command, Stdio},
};
pub(crate) const HOST: &str =
    "build/validation-migration/native-host/validation-host_artefacts/Release/validation-host";
pub(super) const BUNDLE: &str = "build/universal/ElectroBow_artefacts/Release/VST3/ElectroBow.vst3";
const CELLS: &[(u32, usize, u64)] = &[
    (44100, 64, 60),
    (44100, 128, 60),
    (44100, 256, 60),
    (48000, 32, 60),
    (48000, 64, 60),
    (48000, 128, 60),
    (48000, 256, 60),
    (96000, 64, 3),
    (96000, 128, 3),
    (192000, 64, 3),
    (192000, 128, 3),
    (176400, 17, 3),
    (192000, 16, 3),
    (192000, 17, 3),
    (192000, 1, 1),
];
fn input(rate: u32) -> Result<fs::File> {
    let mut file = tempfile::tempfile()?;
    let mut bytes = Vec::with_capacity(8 * rate as usize * 6);
    let mut phase = 0.;
    for i in 0..6 * rate {
        let t = f64::from(i) / f64::from(rate);
        let hz = if t < 2. {
            196.
        } else if t < 3. {
            196. * (0.1 * (TAU * 5. * t).sin()).exp2()
        } else if t < 4. {
            if (i / (rate / 8)).is_multiple_of(2) {
                110.
            } else {
                220.
            }
        } else {
            82.41
        };
        phase += TAU * hz / f64::from(rate);
        for sign in [1., -1.] {
            let x = if t >= 5.5 {
                f32::from_bits(1)
            } else if t >= 4.25 {
                0.
            } else {
                (sign * (0.18 * phase.sin() + 0.06 * (phase * 2. + 0.3).sin())) as f32
            };
            bytes.extend(x.to_le_bytes());
        }
    }
    file.write_all(&bytes)?;
    file.rewind()?;
    Ok(file)
}
fn cell(dir: &Path, fs: u32, b: usize, seconds: u64, mixed: bool) -> Result<Value> {
    let mut proc = Command::new(HOST)
        .arg(BUNDLE)
        .args([fs.to_string(), "2".into(), b.to_string()])
        .args(["50", "1", "0.5", "0.5", "0.5", "0.5", "measure"])
        .arg(seconds.to_string())
        .arg(if mixed { "mixed" } else { "fixed" })
        .stdin(input(fs)?)
        .stdout(Stdio::piped())
        .spawn()?;
    let mut reader = BufReader::new(proc.stdout.take().unwrap());
    let mut hist = BTreeMap::<usize, Histogram>::new();
    let mut miss = Vec::new();
    let mut overhead = [Vec::new(), Vec::new()];
    let mut tick = 0;
    let mut peak = 0.0_f32;
    let res = cpu_resolution();
    let mut elapsed = 0;
    let mut resets = 0;
    let mut sequence = 0;
    loop {
        let mut record = [0u8; 48];
        match reader.read(&mut record[..1])? {
            0 => break,
            1 => {}
            _ => unreachable!(),
        }
        reader.read_exact(&mut record[1..])?;
        let [start, n, wall, cpu, bits, count] = record
            .as_chunks::<8>()
            .0
            .try_into()
            .map(|w: &[[u8; 8]; 6]| w.map(u64::from_le_bytes))
            .unwrap();
        ensure(elapsed == 0, "timing data after terminal")?;
        if n == 0 {
            if overhead[0].len() < 257 {
                overhead[0].push(wall);
                overhead[1].push(cpu);
            } else {
                ensure(start == tick, "terminal host clock")?;
                elapsed = wall;
                resets = count;
            }
            continue;
        }
        let expected = if mixed {
            [64, 127, 17, 1, 8193][sequence % 5]
        } else {
            b
        };
        ensure(
            n == expected as u64 && start == tick && overhead[0].len() == 257,
            "actual host partition clock",
        )?;
        sequence += 1;
        tick += n;
        let p = f32::from_bits(u32::try_from(bits)?);
        ensure(p.is_finite() && p <= 0.980001, "packaged peak")?;
        peak = peak.max(p);
        *hist.entry(expected).or_default().entry(wall).or_default() += 1;
        let deadline = 1e9 * n as f64 / f64::from(fs);
        if wall as f64 >= deadline {
            let off_thread = cpu > 0
                && res.is_some_and(|r| r > 0 && r <= 1000)
                && ((cpu + 2000) as f64) < deadline;
            miss.push(json!({"tick":start,"block":n,"wall":wall,"enclosing_thread_ns":cpu,"off_thread":off_thread}));
        }
    }
    ensure(
        proc.wait()?.success()
            && elapsed >= seconds * 1_000_000_000
            && peak > 0.01
            && (!mixed || resets > 0),
        "packaged timing duration/activity",
    )?;
    let mut rows = Vec::new();
    for (&block, h) in &hist {
        let summary = summarize(h, block, fs)?;
        let unresolved = miss
            .iter()
            .filter(|m| m["block"] == block && m["off_thread"] == false)
            .count();
        let passed = unresolved == 0
            && (summary.p999_ns as f64) < 0.5 * summary.deadline_ns
            && !(block == 64
                && (fs == 48000 && summary.mean_cpu_fraction >= 0.1
                    || fs == 192000 && summary.mean_cpu_fraction >= 0.2));
        rows.push(json!({"block":block,"distribution":summary,"unresolved":unresolved,"within_budget":passed}));
    }
    let value = json!({"rate":fs,"hint":b,"mixed":mixed,"vst3_max_samples":if mixed{8193}else{b},"seconds":seconds,"elapsed_ns":elapsed,"reset_calls":resets,"peak":peak,
        "bracket_medians_ns":overhead.map(|mut v|{v.sort_unstable();v[128]}),"thread_resolution_ns":res,"rows":rows,"misses":miss,"histograms":hist});
    evidence::atomic(&dir.join(format!("cell-{fs}-{b}.json")), &value)?;
    Ok(
        json!({"rate":fs,"hint":b,"rows":rows,"seconds":seconds,"elapsed_ns":elapsed,"reset_calls":resets}),
    )
}
pub fn run(dir: &Path, stress: bool) -> Result<Value> {
    let binary = Path::new(BUNDLE).join("Contents/MacOS/ElectroBow");
    let env = json!({"image":evidence::digest(&binary)?,"host":evidence::digest(Path::new(HOST))?,
        "policy":"I1-09.3-actual-host-B16","os":String::from_utf8(Command::new("sw_vers").output()?.stdout)?,
        "hardware":String::from_utf8(Command::new("sysctl").args(["-n","machdep.cpu.brand_string"]).output()?.stdout)?,
        "qos":"user-interactive","core":"OS scheduled","rate_workload":"6 s repeating locked, moving, replacement, mute, idle and subnormal DI"});
    evidence::atomic(&dir.join("timing-environment.json"), &env)?;
    let mut cells = Vec::new();
    for &(fs, b, seconds) in if stress { &[(48000, 64, 600)] } else { CELLS } {
        cells.push(cell(dir, fs, b, seconds, stress)?);
    }
    Ok(json!({"cells":cells}))
}
pub fn grade(dir: &Path, v: &Value, stress: bool) -> Result<()> {
    let cells = v["cells"].as_array().ok_or("host timing cells")?;
    let expected = if stress {
        &[(48000, 64, 600)][..]
    } else {
        CELLS
    };
    ensure(cells.len() == expected.len(), "host timing inventory")?;
    let mut passes = true;
    for (summary, &(fs, hint, seconds)) in cells.iter().zip(expected) {
        let c = evidence::strict(&fs::read(dir.join(format!("cell-{fs}-{hint}.json")))?)?;
        ensure(
            c["rate"] == fs
                && c["hint"] == hint
                && c["seconds"] == seconds
                && c["mixed"] == stress
                && c["rows"] == summary["rows"]
                && c["elapsed_ns"]
                    .as_u64()
                    .is_some_and(|n| n >= seconds * 1_000_000_000),
            "host timing configuration",
        )?;
        let blocks = if stress {
            vec![1, 17, 64, 127, 8193]
        } else {
            vec![hint]
        };
        let rows = c["rows"].as_array().ok_or("host timing rows")?;
        ensure(rows.len() == blocks.len(), "host partition inventory")?;
        for (r, b) in rows.iter().zip(blocks) {
            let h: Histogram = serde_json::from_value(c["histograms"][b.to_string()].clone())?;
            let dist = summarize(&h, b, fs)?;
            let misses: Vec<_> = c["misses"]
                .as_array()
                .ok_or("misses")?
                .iter()
                .filter(|m| m["block"] == b)
                .collect();
            let mut unresolved = 0;
            for m in &misses {
                let cpu = m["enclosing_thread_ns"]
                    .as_u64()
                    .ok_or("thread observation")?;
                let off_thread = cpu > 0
                    && c["thread_resolution_ns"]
                        .as_u64()
                        .is_some_and(|r| r > 0 && r <= 1000)
                    && (cpu.saturating_add(2000) as f64) < dist.deadline_ns;
                ensure(
                    m["off_thread"] == off_thread
                        && m["wall"]
                            .as_u64()
                            .is_some_and(|n| n as f64 >= dist.deadline_ns),
                    "host miss attribution",
                )?;
                unresolved += usize::from(!off_thread);
            }
            let ok = unresolved == 0
                && (dist.p999_ns as f64) < 0.5 * dist.deadline_ns
                && !(b == 64
                    && (fs == 48000 && dist.mean_cpu_fraction >= 0.1
                        || fs == 192000 && dist.mean_cpu_fraction >= 0.2));
            ensure(
                r["block"] == b
                    && misses.len() as u64 == dist.misses
                    && r["distribution"] == serde_json::to_value(dist)?
                    && r["within_budget"] == ok
                    && r["unresolved"] == unresolved,
                "host distribution reconstruction",
            )?;
            passes &= b < 16 || ok;
        }
    }
    ensure(passes, "packaged callback timing gate")
}
