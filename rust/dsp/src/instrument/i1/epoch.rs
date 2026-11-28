//! Fixed-size per-physical-epoch bank and moving-phase monitor.
use std::f64::consts::{SQRT_2, TAU};

#[derive(Clone, Copy, Default)]
struct Complex {
    re: f64,
    im: f64,
}

impl Complex {
    const ZERO: Self = Self { re: 0., im: 0. };
    fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }
    fn from_polar(radius: f64, angle: f64) -> Self {
        Self::new(radius * angle.cos(), radius * angle.sin())
    }
    fn rotate(self, z: Self) -> Self {
        Self::new(
            self.re * z.re - self.im * z.im,
            self.re * z.im + self.im * z.re,
        )
    }
    fn is_finite(self) -> bool {
        self.re.is_finite() && self.im.is_finite()
    }
}

pub struct Input<'a> {
    pub hz: f64,
    pub m5: f64,
    pub q: [f64; 4],
    pub coefficients: &'a [f64; 12],
    pub observed: bool,
    pub permitted: bool,
}

#[derive(Default, Clone, Copy)]
pub struct Observation {
    pub correction: [f64; 4],
    pub wet: [f64; 4],
    pub scale: f64,
    pub trial: i32,
    pub closed: bool,
    pub realized: bool,
    pub conditioned: bool,
    pub bridge: bool,
    pub available: bool,
    pub veto: bool,
    pub selected: f64,
    pub phase: f64,
    pub target: f64,
    pub feasible: Option<bool>,
}

type Checked<T> = Result<T, i32>;
fn finite(x: f64, site: i32) -> Checked<f64> {
    if x.is_finite() { Ok(x) } else { Err(site) }
}

#[repr(C)]
#[derive(Default)]
pub struct Slew {
    pub value: f64,
    origin: f64,
    destination: f64,
    elapsed: u32,
}
impl Slew {
    pub fn advance(&mut self, dest: f64, n: u32) -> f64 {
        if dest != self.destination {
            self.origin = self.value;
            self.destination = dest;
            self.elapsed = 0;
        }
        if self.value != dest {
            self.elapsed += 1;
            let distance = f64::from(self.elapsed) / f64::from(n);
            let delta = dest - self.origin;
            self.value = if distance >= delta.abs() {
                dest
            } else {
                self.origin + distance.copysign(delta)
            };
        }
        self.value
    }
}

// Row-major lower triangle, then thirteen contiguous six-word projections.
fn tri(i: usize, j: usize) -> usize {
    let hi = i.max(j);
    hi * (hi + 1) / 2 + i.min(j)
}
type Words = [f64; 123];
const U: usize = 21;
const QD: usize = 99;
const YY: usize = 111;
const MM: usize = 115;
const PAIR: usize = 116;
const DIFF: usize = 119;

struct Fit<'a> {
    words: &'a Words,
    n: u32,
}
impl Fit<'_> {
    fn positive(&self, x: f64, magnitude: f64) -> Checked<f64> {
        let tol = finite(64. * f64::from(self.n) * f64::EPSILON * magnitude, 8)?;
        if finite(x, 8)? < -tol {
            Err(8)
        } else {
            Ok(x.max(0.))
        }
    }
    fn energy(&self, a: &[f64], lo: usize, hi: usize) -> Checked<f64> {
        let (mut sum, mut magnitude) = (0., 0.);
        for i in lo..hi {
            for j in lo..hi {
                let term = a[i] * self.words[tri(i, j)] * a[j];
                sum += term;
                magnitude += term.abs();
            }
        }
        self.positive(sum, magnitude)
    }
    fn power(&self, offset: usize, w: f64) -> Checked<f64> {
        let [q, cross, d]: [f64; 3] = self.words[offset..offset + 3].try_into().unwrap();
        let cross = 2. * w * cross;
        let d = (w * w) * d;
        self.positive((q + cross) + d, q.abs() + cross.abs() + d.abs())
    }
    fn passes(&self, a: &[f64], p: f64, neutral: f64, recovery: bool) -> Checked<bool> {
        let fit = self.energy(a, 0, 6)?;
        let rest = self.positive(p - fit, p.abs() + fit)?.sqrt();
        let h1 = self.energy(a, 1, 3)?.sqrt();
        let h2 = self.energy(a, 3, 5)?.sqrt();
        let factor = 10f64.powf(if recovery { 2.85 } else { 3. } / 10.);
        let margin = 10f64.powf(if recovery { 0.30 } else { 0.05 } / 20.);
        let m5 = self.words[MM];
        Ok(m5 > 1e-24
            && neutral > 1e-24
            && h1 >= margin * h2.max(SQRT_2 * a[5].abs()).max(rest) + 1e-12
            && p >= m5 / factor
            && p <= finite(m5 * factor, 4)?
            && p >= neutral / factor
            && p <= finite(neutral * factor, 4)?)
    }
    fn candidate(&self, w: f64) -> Checked<bool> {
        let mut ok = true;
        for j in 0..3 {
            let mut a = [0.; 6];
            let base = U + 18 * j;
            for (i, v) in a.iter_mut().enumerate() {
                *v = finite(self.words[base + i] + w * self.words[base + 6 + i], 4)?;
            }
            ok &= self.passes(&a, self.power(QD + 3 * j, w)?, self.words[QD + 3 * j], true)?;
        }
        Ok(ok && self.power(PAIR, w)? <= 10f64.powf(-2.85) * self.power(QD, w)?)
    }
}
#[repr(C)]
pub struct Epoch {
    blocks: [Words; 2],
    first: [[Complex; 12]; 4],
    second: [[Complex; 12]; 4],
    poles: [Complex; 12],
    taper: [f64; 12],
    fs: f64,
    last_pitch: f64,
    radius: f64,
    pub phase: f64,
    slew: Slew,
    target: f64,
    selected: f64,
    current: usize,
    count: u32,
    length: u32,
    retired_n: u32,
    trial: i32,
    best: i32,
    clean: u32,
    observed: bool,
    valid: bool,
    bridge: bool,
    available: bool,
    live: bool,
    veto: bool,
    pending: bool,
}
impl Epoch {
    pub fn new(fs: f64) -> Self {
        Self {
            fs,
            blocks: [[0.; 123]; 2],
            first: [[Complex::ZERO; 12]; 4],
            second: [[Complex::ZERO; 12]; 4],
            poles: [Complex::ZERO; 12],
            taper: [0.; 12],
            last_pitch: 0.,
            radius: 0.,
            phase: 0.,
            slew: Slew::default(),
            target: 0.,
            selected: 0.,
            current: 0,
            count: 0,
            length: 0,
            retired_n: 0,
            trial: -1,
            best: -1,
            clean: 0,
            observed: true,
            valid: false,
            bridge: false,
            available: false,
            live: false,
            veto: true,
            pending: false,
        }
    }
    #[cfg(feature = "i1-replay")]
    pub fn has_subnormal(&self) -> bool {
        self.first
            .iter()
            .chain(&self.second)
            .flatten()
            .any(|z| z.re.is_subnormal() || z.im.is_subnormal())
    }
    #[cfg(feature = "i1-replay")]
    pub fn timing_position(&self) -> (u32, i32) {
        (self.count, self.trial)
    }
    pub fn stats(&self, retired: bool) -> Words {
        self.blocks[self.current ^ usize::from(retired)]
    }
    fn retire(&mut self, eligible: bool, probe: i32) -> Checked<()> {
        let s = &mut self.blocks[self.current];
        self.retired_n = self.length;
        let inv = if probe == 6 {
            f64::MAX
        } else {
            1. / f64::from(self.length)
        };
        for v in s.iter_mut() {
            *v = finite(*v * inv, 6)?;
        }
        if probe == 7 {
            s[0] = f64::NAN;
        }
        self.valid = true;
        for i in 0..6 {
            let r = (0..6)
                .filter(|&j| j != i)
                .map(|j| s[tri(i, j)].abs())
                .sum::<f64>();
            self.valid &=
                finite(s[tri(i, i)] - r, 7)? >= 0.25 && finite(s[tri(i, i)] + r, 7)? <= 2.;
        }
        self.live = false;
        self.bridge = false;
        if self.valid {
            let mut factor = [0.; 21];
            for i in 0..6 {
                for j in 0..=i {
                    let mut v = s[tri(i, j)];
                    for k in 0..j {
                        v -= factor[tri(i, k)] * factor[tri(j, k)];
                    }
                    factor[tri(i, j)] = finite(
                        if i == j {
                            v.sqrt()
                        } else {
                            v / factor[tri(j, j)]
                        },
                        7,
                    )?;
                }
            }
            for a in s[U..QD].as_chunks_mut::<6>().0 {
                for i in 0..6 {
                    for j in 0..i {
                        a[i] -= factor[tri(i, j)] * a[j];
                    }
                    a[i] = finite(a[i] / factor[tri(i, i)], 7)?;
                }
                for i in (0..6).rev() {
                    for j in i + 1..6 {
                        a[i] -= factor[tri(j, i)] * a[j];
                    }
                    a[i] = finite(a[i] / factor[tri(i, i)], 7)?;
                }
            }
            if probe == 8 {
                s[YY + 3] = -1.;
            }
            let fit = Fit {
                words: s,
                n: self.length,
            };
            self.bridge = fit.passes(&s[U + 72..QD], s[MM], s[MM], false)?;
            self.live = true;
            for j in 0..4 {
                self.live &= fit.passes(&s[U + 18 * j + 12..], s[YY + j], s[QD + 3 * j], false)?;
            }
            self.live &= s[DIFF] <= 10f64.powf(-2.8) * s[YY];
        }
        self.available = self.valid && self.bridge && eligible && self.observed;
        self.phase %= TAU;
        self.observed = true;
        self.count = 0;
        self.trial = 0;
        self.best = -1;
        self.current ^= 1;
        self.blocks[self.current].fill(0.);
        Ok(())
    }
    fn basis(&mut self, f: f64, probe: i32) -> Checked<[f64; 6]> {
        if probe == 1 {
            self.phase = f64::NAN;
        }
        // The previous close reduced phase modulo tau. Each committed step
        // is bounded by the maximum supported pitch at this sample rate.
        let limit = TAU + (f64::from(self.count) + 1.) * TAU * 1320. / self.fs;
        if !(0. ..=limit).contains(&self.phase) {
            return Err(1);
        }
        let inc = if probe == 11 {
            f64::INFINITY
        } else {
            TAU * f / self.fs
        };
        self.phase = finite(self.phase + inc, 1)?;
        let doubled = finite(2. * self.phase, 1)?;
        if doubled > 2. * (limit + TAU * 1320. / self.fs) {
            return Err(1);
        }
        let b = [
            1.,
            self.phase.cos(),
            self.phase.sin(),
            doubled.cos(),
            doubled.sin(),
            if self.count.is_multiple_of(2) {
                1.
            } else {
                -1.
            },
        ];
        if b.iter().all(|x| (-1. ..=1.).contains(x)) {
            Ok(b)
        } else {
            Err(1)
        }
    }
    pub fn tick(&mut self, frame: Input, ramp_ticks: u32) -> Checked<Observation> {
        self.advance::<false>(frame, ramp_ticks, 0)
    }
    #[cfg(feature = "i1-replay")]
    pub fn probe(&mut self, frame: Input, ramp_ticks: u32, site: i32) -> Checked<Observation> {
        self.advance::<true>(frame, ramp_ticks, site)
    }
    fn advance<const PROBE: bool>(
        &mut self,
        frame: Input,
        ramp_ticks: u32,
        site: i32,
    ) -> Checked<Observation> {
        let probe = if PROBE { site } else { 0 };

        let (f, m) = (frame.hz, frame.m5);
        let eligible = frame.permitted;
        if !eligible {
            self.available = false;
            self.pending = false;
            self.target = 0.;
            self.selected = 0.;
            self.clean = 0;
            self.veto = true;
        }
        if self.pending {
            self.target = self.selected;
            self.pending = false;
        }
        if !(65. ..=1320.).contains(&f) {
            return Err(1);
        }
        if self.count == 0 {
            self.length = 2 * (4. * self.fs / f + 0.5).floor() as u32;
        }
        if f != self.last_pitch {
            self.radius = (-TAU * 0.22 * f / self.fs).exp();
            let fa = self.fs / (self.fs / 16000.).floor();
            for k in 0..12 {
                let order = (k + 1) as f64;
                self.poles[k] = Complex::from_polar(self.radius, TAU * order * f / self.fs);
                self.taper[k] = ((0.28 * fa - order * f) / (0.03 * fa)).clamp(0., 1.);
            }
            self.last_pitch = f;
        }
        if probe == 3 {
            self.second[3][0].re = f64::INFINITY;
        }
        if probe == 13 {
            self.first[3][0] = Complex::new(f64::MAX, f64::MAX);
            self.second[3][0] = self.first[3][0];
        }
        let mut d = [0.; 4];
        // Keep the bank recurrences independent and the output reduction in
        // ascending harmonic order. A nonfinite partial sum remains nonfinite.
        let gains: [f64; 12] = std::array::from_fn(|k| {
            let c = if probe == 2 && k == 0 {
                f64::NAN
            } else {
                frame.coefficients[k]
            };
            c * self.taper[k] * 2.
        });
        let inject = 1. - self.radius;
        for (j, sum) in d.iter_mut().enumerate() {
            let x = inject * frame.q[j];
            for k in 0..12 {
                let z = self.poles[k].rotate(self.first[j][k]);
                let z = Complex::new(z.re + x, z.im);
                let zz = self.poles[k].rotate(self.second[j][k]);
                self.first[j][k] = z;
                self.second[j][k] = Complex::new(zz.re + inject * z.re, zz.im + inject * z.im);
            }
            for (g, z) in gains.iter().zip(&self.second[j]) {
                *sum += g * z.re;
            }
            if !sum.is_finite()
                || !self.first[j]
                    .iter()
                    .chain(&self.second[j])
                    .all(|z| z.is_finite())
            {
                // Recover the original first fault in harmonic order on the
                // detection tick, before this private bank can emit or commit.
                let mut partial = 0.;
                for (k, g) in gains.iter().enumerate() {
                    if !self.first[j][k].is_finite() || !self.second[j][k].is_finite() {
                        return Err(3);
                    }
                    if probe == 2 && k == 0 || !frame.coefficients[k].is_finite() {
                        return Err(2);
                    }
                    partial = finite(partial + g * self.second[j][k].re, 3)?;
                }
            }
        }
        let b = self.basis(f, probe)?;
        let trial = self.trial;
        let mut feasible = None;
        if self.trial >= 0 {
            let s = &mut self.blocks[1 - self.current];
            if probe == 4 {
                s[QD + 1] = f64::MAX;
            }
            if probe == 14 {
                s[U] = f64::NAN;
            }
            let index = 16 - self.trial;
            let ok = self.valid
                && Fit {
                    words: s,
                    n: self.retired_n,
                }
                .candidate(f64::from(index) / 16.)?;
            feasible = Some(ok);
            if ok && self.best < 0 {
                self.best = index;
            }
            self.trial += 1;
            if self.trial == 17 {
                self.clean = if ok && self.available && self.live {
                    (self.clean + 1).min(2)
                } else {
                    0
                };
                self.veto = self.clean < 2;
                self.selected = if self.veto {
                    0.
                } else {
                    f64::from(self.best) / 16.
                };
                self.pending = true;
                self.trial = -1;
            }
        }
        let scale = self.slew.advance(self.target, ramp_ticks);
        let mut y = [0.; 4];
        for j in 0..4 {
            let (q, weight, delta) = if probe == 9 && j == 3 {
                (f64::MAX, 1., f64::MAX)
            } else {
                (frame.q[j], scale, d[j])
            };
            y[j] = finite(if weight == 0. { q } else { q + weight * delta }, 9)?;
        }
        let s = &mut self.blocks[self.current];
        // Each word receives one product on this tick. A single finite check
        // over the completed block precedes any retirement or publication.
        for (i, &v) in b.iter().enumerate() {
            for (k, &w) in b[..=i].iter().enumerate() {
                s[tri(i, k)] += v * w;
            }
        }
        for j in 0..4 {
            let base = U + 18 * j;
            for (offset, x) in [(base, frame.q[j]), (base + 6, d[j]), (base + 12, y[j])] {
                for (a, v) in s[offset..offset + 6].iter_mut().zip(b) {
                    *a += v * x;
                }
            }
            let q = frame.q[j];
            s[QD + 3 * j] += q * q;
            s[QD + 3 * j + 1] += q * d[j];
            s[QD + 3 * j + 2] += d[j] * d[j];
            s[YY + j] += y[j] * y[j];
        }
        for (a, v) in s[U + 72..QD].iter_mut().zip(b) {
            *a += v * m;
        }
        s[MM] += m * if probe == 5 { f64::INFINITY } else { m };
        let x = frame.q[1] - frame.q[0];
        let v = d[1] - d[0];
        let diff = y[1] - y[0];
        let pre = frame.q[3] + self.target * d[3];
        s[PAIR] += x * x;
        s[PAIR + 1] += x * v;
        s[PAIR + 2] += v * v;
        s[DIFF] += diff * diff;
        s[120] += pre * pre;
        s[121] += frame.q[3] * y[3];
        s[122] += d[3] * y[3];
        if !s.iter().all(|w| w.is_finite()) {
            return Err(5);
        }
        self.observed &= eligible && frame.observed;
        self.count += 1;
        let closed = self.count == self.length;
        if closed {
            self.retire(eligible, probe)?;
        }
        let terminal = if probe == 10 { f64::MAX } else { y[3] };
        if terminal.abs() > f64::from(f32::MAX) {
            return Err(10);
        }
        Ok(Observation {
            correction: d,
            wet: y,
            scale,
            trial,
            closed,
            realized: self.live,
            conditioned: self.valid,
            bridge: self.bridge,
            available: self.available,
            veto: self.veto,
            selected: self.selected,
            phase: self.phase,
            target: self.target,
            feasible,
        })
    }
}

const _: () = assert!(size_of::<Words>() == 984 && size_of::<Epoch>() == 3912);
