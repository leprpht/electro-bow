//! Private causal monophonic estimator. Each instance owns one generation of one lane.
use super::i1::prepared::Prepared;
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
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
pub enum Rejection {
    Warming,
    InvalidSource,
    UnsupportedBand,
    NoPeriod,
    OutsideRange,
    Ambiguous,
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

pub struct Selector {
    kernels: [[f64; 16]; 3],
}

impl Default for Selector {
    fn default() -> Self {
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
        Self { kernels }
    }
}

impl Selector {
    pub(crate) fn frame(
        &self,
        p: &Prepared,
        clock: super::i1::Clock,
        capture: &super::i1::capture::Capture,
    ) -> Frame {
        let end = clock.tick;
        let age = end - clock.origin + 1;
        let d = p.a1.decimation;
        let a = &capture.analysis;
        let w = a.normalized.len() - 2;
        let span = ((2 * w + 32) * d + 1) as u64;
        let valid = age >= ((2 * w + 1) * d) as u64 && capture.clean >= age.min(span);
        let decision = if capture.clean < age.min(span) {
            Err(Rejection::InvalidSource)
        } else if !valid {
            Err(Rejection::Warming)
        } else {
            self.select(p, capture)
        };
        let chosen = decision.ok();
        let quality = chosen.map_or(0., |(_, depth)| 1. - depth);
        Frame {
            rejection: decision.err(),
            generation: clock.generation,
            end,
            first: clock.origin + age.saturating_sub(span),
            valid,
            hz: chosen.map(|x| x.0),
            quality,
            fast: capture.levels.fast(),
            start: chosen.is_some_and(|x| x.1 < 0.15) && quality >= 0.85,
            follow: chosen.is_some() && quality >= 0.74,
        }
    }

    fn select(
        &self,
        p: &Prepared,
        capture: &super::i1::capture::Capture,
    ) -> Result<(f64, f64), Rejection> {
        let cmnd = &capture.analysis.normalized;
        let w = cmnd.len() - 2;
        let fa = p.fs / p.a1.decimation as f64;
        // W <= 154. Reconstruct quarter-sample ages from the shared A1 ring
        // only on a due hop. Both stereo lanes use the same bounded stack space.
        let mut z = [0.; 310];
        let z = &mut z[..2 * w + 2];
        for (i, x) in z.iter_mut().enumerate() {
            *x = capture.analysis.ring.back(i);
        }
        let h = p.a2_hop / p.a1.decimation;
        let band = z[..h].iter().map(|x| x * x).sum::<f64>() / h as f64;
        if band < (1e-10_f64).max(1e-6 * capture.source_power) {
            return Err(Rejection::UnsupportedBand);
        }
        let mut shifted = [[0.; 310]; 3];
        for (row, kernel) in shifted.iter_mut().zip(&self.kernels) {
            for (dest, window) in row.iter_mut().zip(z.windows(16)) {
                *dest = window.iter().zip(kernel).map(|(x, h)| x * h).sum();
            }
        }
        let phases: [&[f64]; 4] = [z, &shifted[0], &shifted[1], &shifted[2]];
        let reference = &z[8..w - 8];
        let mut best = None;
        let mut best_error = f64::INFINITY;
        for t in 2..=w {
            let (a, b, c) = (cmnd[t - 1], cmnd[t], cmnd[t + 1]);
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
                let shifted = &phases[phase][delay..delay + reference.len()];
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

/// Single-lane adapter for the registered isolated pitch replay.
#[cfg(feature = "i1-replay")]
pub struct Lane {
    p: Prepared,
    capture: super::i1::capture::Capture,
    selector: Selector,
    clock: super::i1::Clock,
}
#[cfg(feature = "i1-replay")]
impl Lane {
    pub fn prepare(fs: f64) -> Option<Self> {
        let p = Prepared::new(fs)?;
        Some(Self {
            capture: super::i1::capture::Capture::new(&p),
            p,
            selector: Default::default(),
            clock: Default::default(),
        })
    }
    pub fn reset(&mut self, generation: u64, origin: u64) {
        self.capture.reset();
        self.clock = super::i1::Clock {
            generation,
            origin,
            tick: origin,
        };
    }
    pub fn push(&mut self, x: f64) -> Option<Frame> {
        let age = self.clock.tick - self.clock.origin;
        self.capture.condition(&self.p, age, x, [0.; 2]);
        let frame = (age + 1)
            .is_multiple_of(self.p.a2_hop as u64)
            .then(|| self.selector.frame(&self.p, self.clock, &self.capture));
        self.clock.tick += 1;
        frame
    }
    pub fn differences(&self) -> &[f64] {
        &self.capture.analysis.difference
    }
    pub fn cmnd(&self) -> &[f64] {
        &self.capture.analysis.normalized
    }
    pub fn select(&self) -> Result<(f64, f64), Rejection> {
        self.selector.select(&self.p, &self.capture)
    }
}
