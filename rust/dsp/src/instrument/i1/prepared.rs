//! Immutable shared analysis kernels and exact host-clock intervals.
use std::f64::consts::{PI, TAU};

pub struct Fir {
    pub decimation: usize,
    half: Box<[f64]>,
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
    pub fn apply(&self, history: &History) -> f64 {
        let mid = self.half.len() - 1;
        let mut sum = 0.;
        if history.valid > 2 * mid {
            // Split only at ring wraps. Both operands then advance through
            // contiguous slices, in the same outside-in summation order.
            let n = history.samples.len();
            let newest_end = if history.next == 0 { n } else { history.next };
            let oldest = (newest_end + n - (2 * mid + 1)) % n;
            let mut hi = newest_end;
            let mut lo = oldest;
            let mut coeff = &self.half[..mid];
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
            for (i, &c) in self.half[..mid].iter().enumerate() {
                sum += c * (history.back(i) + history.back(2 * mid - i));
            }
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
