//! Immutable shared analysis kernels and exact host-clock intervals.
use std::f64::consts::{PI, TAU};

pub struct Fir {
    pub decimation: usize,
    half: Box<[f64]>,
}

const STAGED_PAIRS: usize = 32;

#[derive(Default)]
pub(super) struct FirStage {
    products: [f64; STAGED_PAIRS],
    // Reset-relative target tick. Zero cannot be a staged emission.
    pub(super) target: u64,
}

impl Fir {
    fn new(decimation: usize) -> Self {
        let mid = 16 * decimation;
        let mut half: Box<[_]> = (0..=mid)
            .map(|i| {
                let phase = PI * (i as f64 - mid as f64) / mid as f64;
                let s = PI * (0.68 * (i as f64 - mid as f64) / decimation as f64);
                (0.42 + 0.5 * phase.cos() + 0.08 * (2. * phase).cos())
                    * if s == 0. { 1. } else { s.sin() / s }
            })
            .collect();
        let sum = 2. * half[..mid].iter().sum::<f64>() + half[mid];
        for c in &mut half {
            *c /= sum;
        }
        Self { decimation, half }
    }
    pub(super) fn tick(&self, history: &History, age: u64, stage: &mut FirStage) -> Option<f64> {
        let phase = (age + 1) % self.decimation as u64;
        let mid = self.half.len() - 1;
        if phase == 0 {
            let products = if stage.target == age && age != 0 {
                &stage.products[..]
            } else {
                &[]
            };
            stage.target = 0;
            return Some(self.apply(history, products));
        }
        if phase + 1 == self.decimation as u64 && mid > STAGED_PAIRS {
            // At T-1, both T-relative lags are one smaller. History::back
            // supplies the same positive zero for a sample predating reset.
            for (offset, product) in stage.products.iter_mut().enumerate() {
                let i = mid - STAGED_PAIRS + offset;
                *product = self.half[i] * (history.back(i - 1) + history.back(2 * mid - i - 1));
            }
            stage.target = age + 1;
        }
        None
    }

    fn apply(&self, history: &History, staged: &[f64]) -> f64 {
        let mid = self.half.len() - 1;
        let direct = &self.half[..mid - staged.len()];
        let mut sum = 0.;
        if history.valid > 2 * mid {
            // Split only at ring wraps. Both operands then advance through
            // contiguous slices, in the same outside-in summation order.
            let n = history.samples.len();
            let newest_end = if history.next == 0 { n } else { history.next };
            let oldest = (newest_end + n - (2 * mid + 1)) % n;
            let mut hi = newest_end;
            let mut lo = oldest;
            let mut coeff = direct;
            while !coeff.is_empty() {
                let len = hi.min(n - lo).min(coeff.len());
                let newer = history.samples[hi - len..hi].iter().rev();
                let older = &history.samples[lo..lo + len];
                for ((&a, &b), &c) in newer.zip(older).zip(&coeff[..len]) {
                    sum += c * (a + b);
                }
                coeff = &coeff[len..];
                hi = if hi == len { n } else { hi - len };
                lo = if lo + len == n { 0 } else { lo + len };
            }
        } else {
            for (i, &c) in direct.iter().enumerate() {
                sum += c * (history.back(i) + history.back(2 * mid - i));
            }
        }

        for product in staged {
            sum += product;
        }
        sum + self.half[mid] * history.back(mid)
    }
    pub fn bytes(&self) -> usize {
        size_of_val(&*self.half)
    }
}

pub struct Prepared {
    pub fs: f64,
    pub source_rate: f64,
    pub a1: Fir,
    pub i1: Fir,
    pub hp: f64,
    pub coefficient_alpha: f64,
    pub rms_alpha: f64,
    pub slow_alpha: f64,
    pub bright_alpha: f64,
    pub bucket_ticks: u64,
    pub a2_hop: usize,
    pub hop: usize,
    pub window_max: usize,
    pub slice: usize,
    pub ramp: u32,
    pub acquisition_expiry_ticks: u64,
}

impl Prepared {
    pub fn new(fs: f64) -> Option<Self> {
        if !(32000. ..=192000.).contains(&fs) {
            return None;
        }
        // For supported normal rates the binary64 denominator is a power of two
        // between 2^35 and 2^38. Both products fit in u64 before the ceiling.
        let bits = fs.to_bits();
        let numerator = (1u64 << 52) | (bits & ((1u64 << 52) - 1));
        let denominator = 1u64 << (1075 - (bits >> 52));
        let di = (fs / 16000.).floor() as usize;
        let da = (fs / 8000.).floor() as usize;
        let source_rate = fs / di as f64;
        let hop = di * (0.005 * source_rate).round() as usize;
        let window_max = (4. * source_rate / 65.).ceil() as usize + 1;
        Some(Self {
            fs,
            source_rate,
            a1: Fir::new(da),
            i1: Fir::new(di),
            hp: (-TAU * 30. / fs).exp(),
            coefficient_alpha: -(-1. / (0.015 * fs)).exp_m1(),
            slow_alpha: -(-1. / (0.045 * fs)).exp_m1(),
            bright_alpha: -(-1. / (0.025 * fs)).exp_m1(),
            bucket_ticks: (0.001 * fs).round() as u64,
            rms_alpha: -(-1. / (0.004 * fs)).exp_m1(),
            a2_hop: da * (0.005 * fs / da as f64).round() as usize,
            hop,
            window_max,
            slice: window_max.div_ceil(hop),
            ramp: (0.005 * fs).round() as u32,
            acquisition_expiry_ticks: (3 * numerator).div_ceil(25 * denominator),
        })
    }
}

pub struct History {
    samples: Box<[f64]>,
    next: usize,
    pub valid: usize,
}
impl History {
    pub fn new(n: usize) -> Self {
        Self {
            samples: vec![0.; n].into_boxed_slice(),
            next: 0,
            valid: 0,
        }
    }
    pub fn reset(&mut self) {
        self.next = 0;
        self.valid = 0;
    }
    pub(super) fn reset_zero_filled(&mut self) {
        self.reset();
        self.samples.fill(0.);
    }
    pub fn push(&mut self, x: f64) {
        self.samples[self.next] = x;
        self.next += 1;
        if self.next == self.samples.len() {
            self.next = 0;
        }
        self.valid = (self.valid + 1).min(self.samples.len());
    }
    // The first contiguous group of valid lags starting at 'lag', in
    // reverse chronological storage order. The caller has checked coverage.
    pub(super) fn descending(&self, lag: usize, limit: usize) -> &[f64] {
        let end = if self.next > lag {
            self.next - lag
        } else {
            self.samples.len() - (lag - self.next)
        };
        &self.samples[end - limit.min(end)..end]
    }
    pub fn back(&self, lag: usize) -> f64 {
        if lag >= self.valid {
            return 0.;
        }
        let end = if self.next > lag {
            self.next
        } else {
            self.next + self.samples.len()
        };
        self.samples[end - 1 - lag]
    }
    pub fn bytes(&self) -> usize {
        size_of_val(&*self.samples)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Literal chronological history, independent of the production ring
    // traversal and of the staging buffers. Sample zero precedes all input.
    fn direct(fir: &Fir, samples: &[f64]) -> f64 {
        let back = |k: usize| samples.len().checked_sub(k + 1).map_or(0., |i| samples[i]);
        let mid = fir.half.len() - 1;
        let mut sum = 0.;
        for (i, &c) in fir.half[..mid].iter().enumerate() {
            sum += c * (back(i) + back(2 * mid - i));
        }
        sum + fir.half[mid] * back(mid)
    }

    #[test]
    fn staged_words_and_ownership() {
        let mut rates = vec![
            32000.,
            44100.,
            48000.,
            88200.,
            96000.,
            176400.,
            192000.,
            32008.333333333336,
            97531.375,
        ];
        for hz in (40000..=192000).step_by(8000) {
            let fs = f64::from(hz);
            rates.extend([fs.next_down(), fs]);
            if fs < 192000. {
                rates.push(fs.next_up());
            }
        }
        let mut emissions = 0;
        for fs in rates {
            let p = Prepared::new(fs).unwrap();
            let capacity = 32 * p.a1.decimation + 1;
            let mut lanes = [0, 1].map(|_| {
                (
                    History::new(capacity),
                    Vec::new(),
                    [FirStage::default(), FirStage::default()],
                )
            });
            let mut state = 37u64;
            for tick in 0..4 * capacity {
                for (lane, (ring, samples, stages)) in lanes.iter_mut().enumerate() {
                    // Reset one lane between staging and emission, leaving its
                    // peer's words intact. Reset again after the nonfinite tail.
                    if (lane == 0 && tick == 2 * capacity - 3) || tick == 3 * capacity {
                        ring.reset();
                        samples.clear();
                        stages.iter_mut().for_each(|s| s.target = 0);
                    }
                    state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                    let x = match tick {
                        t if t == 3 * capacity - 15 => f64::INFINITY,
                        t if t == 3 * capacity - 9 => f64::from_bits(0x7ff8_0000_0000_0012),
                        t if t % 13 == 0 => -0.,
                        t if t % 7 == 0 => f64::from_bits(1),
                        _ => (state as i64) as f64 / (i64::MAX as f64),
                    };
                    let age = samples.len();
                    samples.push(x);
                    ring.push(x);
                    for (fir, stage) in [&p.a1, &p.i1].into_iter().zip(stages) {
                        let value = fir.tick(ring, age as u64, stage);
                        assert_eq!(value.is_some(), (age + 1).is_multiple_of(fir.decimation));
                        if let Some(y) = value {
                            let expected = direct(fir, samples);
                            assert_eq!(y.to_bits(), expected.to_bits(), "{fs} {tick} lane {lane}");
                            emissions += 1;
                        }
                    }
                }
            }
        }
        eprintln!("{emissions} matched emission words");
    }
}
