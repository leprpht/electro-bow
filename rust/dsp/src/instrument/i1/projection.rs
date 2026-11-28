//! One snapshot borrows a chronological interval in the prepared decimated ring.
//! Subsequent emissions cannot overwrite the interval before its publication hop.
use super::prepared::*;
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Token {
    pub generation: u64,
    pub serial: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct Support {
    pub owner: Token,
    pub tick: u64,
    pub hz: f64,
    pub quality: f64,
    pub amplitude: f64,
    pub floor: f64,
    pub movement: f64,
    pub supported: bool,
    pub compatible: bool,
}
impl Support {
    pub fn good(self, owner: Token) -> bool {
        self.owner == owner
            && self.supported
            && self.compatible
            && (65. ..=1320.).contains(&self.hz)
            && (0.74..=1.).contains(&self.quality)
            && self.amplitude.is_finite()
            && self.amplitude >= (3. * self.floor).max(0.001)
            && (0.0001..=0.002).contains(&self.floor)
            && (0. ..=1.).contains(&self.movement)
    }
    pub fn matches(self, owner: Token, hz: f64) -> bool {
        self.good(owner) && (1200. * (self.hz / hz).log2()).abs() <= 25.
    }
}

#[derive(Clone, Copy)]
pub struct Feature {
    pub owner: Token,
    pub snapshot: u64,
    pub db: [f64; 12],
}
pub struct Completed {
    pub feature: Feature,
    pub hz: f64,
    pub alpha: f64,
}
pub struct Job {
    pub frame: Support,
    pub snapshot: u64,
    pub count: usize,
    pub cursor: usize,
    orders: usize,
    phase: [[f64; 2]; 12],
    rotation: [[f64; 2]; 12],
    hann_phase: [f64; 2],
    hann_rotation: [f64; 2],
    sum: f64,
    weight: f64,
    weighted: [[f64; 2]; 12],
    unit: [[f64; 2]; 12],
}
fn unit(angle: f64) -> [f64; 2] {
    let (sin, cos) = angle.sin_cos();
    [cos, sin]
}
fn rotate(phase: &mut [f64; 2], [re, im]: [f64; 2]) {
    let [x, y] = *phase;
    *phase = [x * re - y * im, x * im + y * re];
}
impl Job {
    pub fn new(p: &Prepared, frame: Support, snapshot: u64, count: usize) -> Self {
        Self {
            frame,
            snapshot,
            count,
            cursor: 0,
            orders: ((0.28 * p.source_rate / frame.hz).floor() as usize).min(12),
            phase: [[1., 0.]; 12],
            rotation: std::array::from_fn(|k| {
                unit(-TAU * frame.hz * (k + 1) as f64 / p.source_rate)
            }),
            hann_phase: [1., 0.],
            hann_rotation: unit(TAU / (count - 1) as f64),

            sum: 0.,
            weight: 0.,
            weighted: [[0.; 2]; 12],
            unit: [[0.; 2]; 12],
        }
    }
    pub fn advance(&mut self, p: &Prepared, ring: &History, tick: u64) {
        let extra = ((tick - self.snapshot) / p.i1.decimation as u64) as usize;
        let end = (self.cursor + p.slice).min(self.count);
        for i in self.cursor..end {
            let x = ring.back(extra + self.count - 1 - i);
            let h = 0.5 - 0.5 * self.hann_phase[0];
            rotate(&mut self.hann_phase, self.hann_rotation);
            self.sum += x;
            self.weight += h;
            for k in 0..self.orders {
                let [cos, sin] = self.phase[k];
                rotate(&mut self.phase[k], self.rotation[k]);
                for (component, v) in [cos, sin].into_iter().enumerate() {
                    let w = h * v;
                    self.weighted[k][component] += x * w;
                    self.unit[k][component] += w;
                }
            }
        }
        self.cursor = end;
    }
    pub fn finish(&self, p: &Prepared) -> Option<Completed> {
        let mean = self.sum / self.count as f64;
        let mut amp = [0.; 12];
        for (k, a) in amp[..self.orders].iter_mut().enumerate() {
            let [re, im] = std::array::from_fn(|j| self.weighted[k][j] - mean * self.unit[k][j]);
            *a = 2. * re.hypot(im) / self.weight;
            if !a.is_finite() {
                return None;
            }
        }
        let floor = (3. * self.frame.floor)
            .max(1e-5)
            .max(0.015 * amp.into_iter().fold(0., f64::max));
        let reliability = amp.map(|a| ((a - floor) / (3. * floor)).clamp(0., 1.));
        if reliability.iter().filter(|&&r| r > 0.).count() < 2 {
            return None;
        }
        let level: [_; 12] =
            std::array::from_fn(|k| 20. * (((k + 1) as f64) * amp[k].max(floor)).log10());
        let center = level
            .iter()
            .zip(reliability)
            .map(|(l, r)| l * r)
            .sum::<f64>()
            / reliability.iter().sum::<f64>();
        let db =
            std::array::from_fn(|k| (0.45 * (level[k] - center) * reliability[k]).clamp(-5., 5.));
        Some(Completed {
            feature: Feature {
                owner: self.frame.owner,
                snapshot: self.snapshot,
                db,
            },
            hz: self.frame.hz,
            alpha: (-(-(p.hop as f64) / (p.fs * (0.060 - 0.040 * self.frame.movement))).exp_m1()),
        })
    }
}
