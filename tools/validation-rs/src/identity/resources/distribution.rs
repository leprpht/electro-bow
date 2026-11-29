//! Nanosecond bins retain the complete wall-time distribution. Thread time
//! encloses the inner wall bracket; a small CPU delta can bound computation.
use super::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Histogram = BTreeMap<u64, u64>;
#[derive(Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Summary {
    pub callbacks: u64,
    pub samples: u64,
    pub wall_ns: u64,
    pub deadline_ns: f64,
    pub mean_cpu_fraction: f64,
    pub p50_ns: u64,
    pub p99_ns: u64,
    pub p999_ns: u64,
    pub max_ns: u64,
    pub misses: u64,
}
pub fn summarize(h: &Histogram, b: usize, rate: u32) -> Result<Summary> {
    let deadline = 1e9 * b as f64 / f64::from(rate);
    let mut n = 0u64;
    let mut total = 0u64;
    let mut misses = 0;
    for (&ns, &count) in h {
        ensure(count > 0, "empty timing bin")?;
        n = n.checked_add(count).ok_or("callback count overflow")?;
        total = total
            .checked_add(ns.checked_mul(count).ok_or("duration overflow")?)
            .ok_or("duration sum overflow")?;
        if ns as f64 >= deadline {
            misses += count;
        }
    }
    ensure(n > 0 && total > 0, "empty timing distribution")?;
    let quantile = |p: u64| {
        let rank = (u128::from(n) * u128::from(p)).div_ceil(1000);
        let mut count = 0;
        h.iter()
            .find_map(|(&ns, &freq)| {
                count += u128::from(freq);
                (count >= rank).then_some(ns)
            })
            .unwrap()
    };
    Ok(Summary {
        callbacks: n,
        samples: n.checked_mul(b as u64).ok_or("sample count overflow")?,
        wall_ns: total,
        deadline_ns: deadline,
        mean_cpu_fraction: total as f64 / (n as f64 * deadline),
        p50_ns: quantile(500),
        p99_ns: quantile(990),
        p999_ns: quantile(999),
        max_ns: *h.last_key_value().unwrap().0,
        misses,
    })
}

#[derive(Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Context {
    // Two-bit masks represent the lanes on which an event occurred in this callback.
    pub active: u8,
    pub closed: u8,
    pub trial: u8,
    pub launch: u8,
    pub replacement: u8,
    pub fault: u8,
    pub reset: bool,
    pub i1_fir: bool,
    pub a1_fir: bool,
    pub a2_hop: bool,
    pub close_with_a2: u8,
    pub dual_close: bool,
    pub close_with_peer_trial: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Miss {
    pub tick: u64,
    pub block: usize,
    pub rate: u32,
    pub workload: String,
    pub wall_ns: u64,
    pub deadline_ns: f64,
    pub wall_start_ns: u64,
    pub cpu_resolution_ns: Option<u64>,
    pub thread_start_ns: Option<u64>,
    pub thread_end_ns: Option<u64>,
    pub core_before: Option<usize>,
    pub core_after: Option<usize>,
    pub disposition: String,
    pub context: Context,
}
impl Miss {
    pub fn attribution(&self) -> &'static str {
        // Charge an additional 2 us for endpoint quantization. Equal sampled
        // CPU IDs cannot establish uninterrupted residency.
        match self
            .thread_start_ns
            .zip(self.thread_end_ns)
            .and_then(|(a, b)| b.checked_sub(a))
        {
            Some(ns)
                if self.cpu_resolution_ns.is_some_and(|r| r > 0 && r <= 1000)
                    && (ns.saturating_add(2000) as f64) < self.deadline_ns =>
            {
                "off-thread interval"
            }
            _ => "unresolved",
        }
    }
}
pub fn cpu_resolution() -> Option<u64> {
    #[cfg(unix)]
    {
        let mut t = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: on success the OS writes one timespec into the live slot.
        if unsafe { libc::clock_getres(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) } == 0 {
            return Some(t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64);
        }
    }
    None
}

pub fn wall_ns() -> u64 {
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn clock_gettime_nsec_np(clock: libc::clockid_t) -> u64;
        }
        // SAFETY: constant Darwin uptime clock, with no pointer arguments.
        unsafe { clock_gettime_nsec_np(libc::CLOCK_UPTIME_RAW) }
    }
    #[cfg(not(target_os = "macos"))]
    {
        static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        START.get_or_init(Instant::now).elapsed().as_nanos() as u64
    }
}
pub fn thread_ns() -> Option<u64> {
    #[cfg(unix)]
    {
        let mut t = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: the kernel initializes the supplied timespec on success.
        if unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) } == 0 {
            return Some(t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64);
        }
    }
    None
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    pub rate: u32,
    pub block: usize,
    pub activity: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    // Absolute event tick and the wall duration of its enclosing callback.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub collision_samples: Vec<(u64, u64)>,
    pub histogram: Histogram,
    pub collision_histograms: BTreeMap<String, Histogram>,
    pub summary: Summary,
    pub first_tick: u64,
    pub end_tick: u64,
    pub clock_span_ns: [u64; 2],
    pub max_at_tick: u64,
    pub elapsed_ns: u64,
    pub outside_ns: u64,
    pub empty_bracket_ns: u64,
    pub instrumentation_ns: u64,
    pub sampled_cores: BTreeMap<usize, u64>,
    pub subnormal_output: bool,
}
impl Row {
    pub fn filename(&self) -> String {
        format!("{}-{}-{}.misses.json", self.rate, self.block, self.activity)
    }
    pub fn grade(
        &self,
        dir: &Path,
        current: bool,
        failures: &mut Vec<String>,
    ) -> Result<Vec<Miss>> {
        let s = summarize(&self.histogram, self.block, self.rate)?;
        ensure(self.summary == s, "reconstructed callback distribution")?;
        let [start, end] = self.clock_span_ns;
        ensure(
            end.checked_sub(start).is_some_and(|span| {
                if self.activity == "stress" {
                    span >= self.elapsed_ns
                } else {
                    span == self.elapsed_ns
                }
            }) && self.max_at_tick >= self.first_tick
                && self.max_at_tick < self.end_tick
                && (self.activity == "stress"
                    || self.end_tick.checked_sub(self.first_tick) == Some(s.samples))
                && self
                    .sampled_cores
                    .values()
                    .map(|n| u128::from(*n))
                    .sum::<u128>()
                    <= u128::from(s.callbacks),
            "callback clock inventory",
        )?;
        if self.activity == "collision" {
            let mut event_bins = Histogram::new();
            let required = super::collisions::NAMES
                .into_iter()
                .chain(["late signed fault / FIR"]);
            for name in required {
                let h = self
                    .collision_histograms
                    .get(name)
                    .ok_or("missing actual collision")?;
                let _ = summarize(h, 1, self.rate)?;
                for (&ns, &n) in h {
                    let bin = event_bins.entry(ns).or_default();
                    *bin = bin.checked_add(n).ok_or("collision count overflow")?;
                }
            }
            ensure(
                self.collision_histograms.len() == 9
                    && event_bins
                        .iter()
                        .all(|(ns, n)| self.histogram.get(ns).is_some_and(|v| v >= n)),
                "actual collision timing inventory",
            )?;
        } else {
            ensure(
                self.collision_histograms.is_empty(),
                "unexpected collision timing",
            )?;
        }
        let raw: Vec<Miss> = serde_json::from_value(evidence::strict(&std::fs::read(
            dir.join(self.filename()),
        )?)?)?;
        let mut bins = Histogram::new();
        let mut previous = None;
        let mut unresolved = false;
        for m in &raw {
            ensure(
                m.rate == self.rate
                    && m.block == self.block
                    && m.workload == self.activity
                    && m.deadline_ns == s.deadline_ns
                    && m.wall_ns as f64 >= s.deadline_ns
                    && m.wall_start_ns >= start
                    && m.wall_start_ns
                        .checked_add(m.wall_ns)
                        .is_some_and(|t| t <= end)
                    && m.tick >= self.first_tick
                    && previous.is_none_or(|p| p < m.tick),
                "deadline record identity",
            )?;
            if self.activity == "stress" {
                let cycle = super::matrix::STRESS.iter().sum::<usize>() as u64;
                ensure(
                    m.tick < self.end_tick && m.tick % cycle == self.first_tick,
                    "stress miss block position",
                )?;
            } else {
                let off = m.tick - self.first_tick;
                ensure(
                    off < s.samples && off.is_multiple_of(self.block as u64),
                    "deadline record tick",
                )?;
            }
            ensure(
                m.disposition == m.attribution(),
                "unsupported deadline attribution",
            )?;
            let c = &m.context;
            ensure(
                [
                    c.active,
                    c.closed,
                    c.trial,
                    c.launch,
                    c.replacement,
                    c.fault,
                    c.close_with_a2,
                ]
                .into_iter()
                .all(|mask| mask <= 3),
                "callback lane mask domain",
            )?;
            unresolved |= m.disposition == "unresolved";
            previous = Some(m.tick);
            *bins.entry(m.wall_ns).or_default() += 1;
        }
        ensure(
            bins == self
                .histogram
                .range((s.deadline_ns.ceil() as u64)..)
                .map(|(&k, &v)| (k, v))
                .collect(),
            "deadline records versus histogram",
        )?;
        if s.misses > 0 {
            ensure(
                raw.iter()
                    .any(|m| m.wall_ns == s.max_ns && m.tick == self.max_at_tick),
                "maximum deadline record",
            )?;
        }
        ensure(
            s.wall_ns.checked_add(self.outside_ns) == Some(self.elapsed_ns),
            "timed and outside duration",
        )?;
        ensure(
            self.subnormal_output == (self.activity == "subnormal-banks"),
            "timed subnormal coverage",
        )?;
        let mut record_failure = |reason: &str| -> Result<()> {
            if !current {
                return ensure(false, reason);
            }
            failures.push(format!(
                "{}/{}/{} {reason}",
                self.rate, self.block, self.activity
            ));
            Ok(())
        };
        if self.block >= 16 && s.p999_ns as f64 >= 0.5 * s.deadline_ns {
            record_failure("p99.9 deadline")?;
        }
        if self.block == 64
            && [48000, 192000].contains(&self.rate)
            && s.mean_cpu_fraction >= if self.rate == 48000 { 0.1 } else { 0.2 }
        {
            record_failure("mean stereo CPU")?;
        }
        if unresolved && (!current || self.block >= 16) {
            record_failure("unattributed callback deadline misses")?;
        }
        Ok(raw)
    }
}
