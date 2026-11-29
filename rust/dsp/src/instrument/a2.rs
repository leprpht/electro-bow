//! Private causal monophonic estimator. Each instance owns one generation of one lane.
use super::i1::prepared::{History, Prepared};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Frame {
    pub rejection: Option<Rejection>,
    pub generation: u64,
    pub end: u64,
    pub first: u64,
    pub valid: bool,
    pub hz: Option<f64>,
    pub quality: f64,
    pub fast: f64,
    pub start: bool,
    pub follow: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rejection {
    Warming,
    InvalidSource,
    NoPeriod,
    OutsideRange,
    Ambiguous,
}

// Duplicated history makes age slices contiguous even across the wrap.
struct Ages {
    values: Box<[f64]>,
    head: usize,
}
impl Ages {
    fn new(n: usize) -> Self {
        Self {
            values: vec![0.; 2 * n].into(),
            head: 0,
        }
    }
    fn push(&mut self, x: f64) {
        let n = self.values.len() / 2;
        self.head = if self.head == 0 { n - 1 } else { self.head - 1 };
        self.values[self.head] = x;
        self.values[self.head + n] = x;
    }
    fn ages(&self) -> &[f64] {
        &self.values[self.head..self.head + self.values.len() / 2]
    }
}

pub(crate) struct Lane {
    p: Prepared,
    hp: History,
    state: f64,
    prev: f64,
    energy: f64,
    age: u64,
    origin: u64,
    generation: u64,
    clean: u64,
    phases: [Ages; 4],
    kernels: [[f64; 16]; 3],
    pub(crate) differences: Box<[f64]>,
    pub(crate) cmnd: Box<[f64]>,
    rebase: usize,
}
fn vertex(a: f64, b: f64, c: f64) -> (f64, f64) {
    let curvature = a - 2. * b + c;
    let slope = (c - a) * 0.5;
    let u = if curvature > 1e-12 {
        (-slope / curvature).clamp(-0.5, 0.5)
    } else {
        0.
    };
    (u, b + u * (slope + 0.5 * u * curvature))
}
impl Lane {
    pub(crate) fn prepare(rate: f64) -> Option<Self> {
        let p = Prepared::new(rate)?;
        let w = (rate / p.a1.decimation as f64 / 65.).ceil() as usize;
        let kernels = std::array::from_fn(|phase| {
            let mut kernel = std::array::from_fn(|j| {
                let x = j as f64 - 7. - (phase + 1) as f64 / 4.;
                let a = PI * x;
                a.sin() / a * (0.42 + 0.5 * (a / 8.).cos() + 0.08 * (a / 4.).cos())
            });
            let sum: f64 = kernel.iter().sum();
            for h in &mut kernel {
                *h /= sum;
            }
            kernel
        });
        Some(Self {
            hp: History::new(32 * p.a1.decimation + 1),
            p,
            state: 0.,
            prev: 0.,
            energy: 0.,
            age: 0,
            origin: 0,
            generation: 0,
            clean: 0,
            phases: std::array::from_fn(|_| Ages::new(2 * w + 2)),
            kernels,
            differences: vec![0.; w + 2].into(),
            cmnd: vec![1.; w + 2].into(),
            rebase: 1,
        })
    }
    pub(crate) fn reset(&mut self, generation: u64, origin: u64) {
        self.hp.reset();
        for phase in &mut self.phases {
            phase.values.fill(0.);
            phase.head = 0;
        }
        self.differences.fill(0.);
        self.cmnd.fill(1.);
        self.state = 0.;
        self.prev = 0.;
        self.energy = 0.;
        self.age = 0;
        self.clean = 0;
        self.origin = origin;
        self.generation = generation;
        self.rebase = 1;
    }
    pub(crate) fn push(&mut self, x: f64) -> Option<Frame> {
        // The source boundary uses sanitized FS values. Reject malformed replay samples.
        let x = if x.is_finite() {
            self.clean = self.clean.saturating_add(1);
            x.clamp(-16., 16.)
        } else {
            self.clean = 0;
            0.
        };
        self.state = self.p.hp * (self.state + x - self.prev);
        self.prev = x;
        self.energy += self.p.rms_alpha * (self.state * self.state - self.energy);
        self.hp.push(self.state);
        self.age += 1;
        let d = self.p.a1.decimation;
        if !self.age.is_multiple_of(d as u64) {
            return None;
        }
        self.phases[0].push(self.p.a1.apply(&self.hp));
        let (integer, fractional) = self.phases.split_at_mut(1);
        let z = integer[0].ages();
        for (phase, kernel) in fractional.iter_mut().zip(&self.kernels) {
            // Current fractional sample is at age 7 + phase/4.
            phase.push(z.iter().zip(kernel).map(|(x, h)| x * h).sum());
        }
        let w = self.differences.len() - 2;
        for (k, v) in self.differences.iter_mut().enumerate().skip(1) {
            *v += (z[0] - z[k]).powi(2) - (z[w] - z[w + k]).powi(2);
        }
        if !self.age.is_multiple_of(self.p.a2_hop as u64) {
            return None;
        }
        let k = self.rebase;
        self.differences[k] = z[..w]
            .iter()
            .zip(&z[k..])
            .map(|(a, b)| (a - b).powi(2))
            .sum();
        self.rebase = 1 + k % (w + 1);
        let mut sum = 0.;
        for (k, (&v, c)) in self
            .differences
            .iter()
            .zip(&mut self.cmnd)
            .enumerate()
            .skip(1)
        {
            let v = v.max(0.);
            sum += v;
            *c = if sum > 1e-12 { k as f64 * v / sum } else { 1. };
        }
        let span = ((2 * w + 32) * d + 1) as u64;
        let end = self.origin.checked_add(self.age - 1)?;
        let valid = self.age >= ((2 * w + 1) * d) as u64 && self.clean >= self.age.min(span);
        let decision = if valid {
            self.select()
        } else if self.clean < self.age.min(span) {
            Err(Rejection::InvalidSource)
        } else {
            Err(Rejection::Warming)
        };
        let chosen = decision.ok();
        let quality = chosen.map_or(0., |(_, depth)| 1. - depth);
        Some(Frame {
            rejection: decision.err(),
            generation: self.generation,
            end,
            first: self.origin + (self.age.saturating_sub(span)),
            valid,
            hz: chosen.map(|(hz, _)| hz),
            quality,
            fast: self.energy.max(0.).sqrt(),
            start: chosen.is_some_and(|(_, depth)| depth < 0.15) && quality >= 0.85,
            follow: chosen.is_some() && quality >= 0.74,
        })
    }
    pub(crate) fn select(&self) -> Result<(f64, f64), Rejection> {
        let w = self.cmnd.len() - 2;
        let fa = self.p.fs / self.p.a1.decimation as f64;
        let z = self.phases[0].ages();
        let reference = &z[8..w - 8];
        let mut best = None;
        let mut best_error = f64::INFINITY;
        for t in 2..=w {
            let (a, b, c) = (self.cmnd[t - 1], self.cmnd[t], self.cmnd[t + 1]);
            if b > a || b >= c {
                continue;
            }
            let depth = vertex(a, b, c).1.clamp(0., 1.);
            if t > 12 && depth > 0.26 {
                continue;
            }
            let mut scores = [0.; 7];
            for (j, score) in scores.iter_mut().enumerate() {
                let quarter = 4 * t + j - 3;
                let phase = quarter % 4;
                let delay = 8 + quarter / 4 - if phase == 0 { 0 } else { 7 };
                let shifted = &self.phases[phase].ages()[delay..delay + reference.len()];
                let (mut diff, mut energy) = (0., 0.);
                for (&x, &y) in reference.iter().zip(shifted) {
                    diff += (x - y).powi(2);
                    energy += x * x + y * y;
                }
                *score = diff / energy.max(1e-12);
            }
            let j = (0..7)
                .min_by(|&a, &b| scores[a].total_cmp(&scores[b]))
                .unwrap();
            let (u, error) = if j > 0 && j < 6 {
                vertex(scores[j - 1], scores[j], scores[j + 1])
            } else {
                (0., scores[j])
            };
            let hz = fa / (t as f64 + (j as f64 - 3. + u) * 0.25);
            let error = error.max(0.);
            if hz > 1320. * 1.005 && error <= 0.001 {
                return Err(Rejection::OutsideRange);
            }
            let depth = if error <= 0.001 {
                error
            } else {
                depth.max(error)
            };
            if !(65. * 0.995..=1320. * 1.005).contains(&hz) || depth > 0.26 {
                continue;
            }
            if error + 0.001 < best_error {
                best = Some((hz.clamp(65., 1320.), depth));
                best_error = error;
                if error <= 0.001 {
                    break;
                }
            }
        }
        let (hz, depth) = best.ok_or(Rejection::NoPeriod)?;
        let step = (2. * PI * hz / fa).sin_cos();
        let (mut sin, mut cos) = (0., 1.);
        let (mut real, mut imag, mut power) = (0., 0., 0.);
        let period = fa / hz;
        let aperture = ((2 * w) as f64 / period).floor() * period;
        let taper = (2. * PI / aperture).sin_cos();
        let (mut ts, mut tc) = (0., 1.);
        let mut weights = 0.;
        for &x in &z[..=aperture.floor() as usize] {
            let weight = 0.5 * (1. - tc);
            (ts, tc) = (ts * taper.1 + tc * taper.0, tc * taper.1 - ts * taper.0);
            weights += weight;
            let sample = x * weight;
            real += sample * cos;
            imag += sample * sin;
            power += sample * x;
            (sin, cos) = (sin * step.1 + cos * step.0, cos * step.1 - sin * step.0);
        }
        let fraction = 2. * (real * real + imag * imag) / (weights * power).max(1e-24);
        if fraction < 0.0003 || best_error > 0.075 || (best_error > 0.025 && fraction < 0.08) {
            return Err(Rejection::Ambiguous);
        }
        Ok((hz, depth))
    }
}
