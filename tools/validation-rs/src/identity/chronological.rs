//! Offline binary64 reconstruction. Work harmonic by harmonic over an owned
//! source window. Neither the production ring nor its sliced job is involved.
use std::f64::consts::{PI, TAU};

pub(super) struct SymmetricFir(Vec<f64>);
impl SymmetricFir {
    pub fn new(d: usize) -> Self {
        let m = 16 * d;
        let mut taps: Vec<_> = (0..=m)
            .map(|i| {
                let offset = i as f64 - m as f64;
                let angle = PI * offset / m as f64;
                let sinc = PI * (0.68 * offset / d as f64);
                let window = 0.42 + 0.5 * angle.cos() + 0.08 * (2. * angle).cos();
                window * if i == m { 1. } else { sinc.sin() / sinc }
            })
            .collect();
        let norm = 2. * taps[..m].iter().sum::<f64>() + taps[m];
        taps.iter_mut().for_each(|x| *x /= norm);
        Self(taps)
    }
    pub fn apply(&self, history: &[f64]) -> f64 {
        let sample = |lag| {
            history
                .len()
                .checked_sub(1 + lag)
                .map_or(0., |i| history[i])
        };
        let m = self.0.len() - 1;
        self.0[..m]
            .iter()
            .enumerate()
            .fold(0., |s, (i, c)| s + c * (sample(i) + sample(2 * m - i)))
            + self.0[m] * sample(m)
    }
}

fn phases(angle: f64) -> impl Iterator<Item = (f64, f64)> {
    let (sin, cos) = angle.sin_cos();
    std::iter::successors(Some((1., 0.)), move |&(x, y)| {
        Some((x * cos - y * sin, x * sin + y * cos))
    })
}

pub(super) fn target(x: &[f64], fa: f64, hz: f64, noise: f64) -> Option<[f64; 12]> {
    let window: Vec<_> = phases(TAU / (x.len() - 1) as f64)
        .take(x.len())
        .map(|(c, _)| 0.5 - 0.5 * c)
        .collect();
    let weight = window.iter().sum::<f64>();
    let mean = x.iter().sum::<f64>() / x.len() as f64;
    let mut amp = [0.; 12];
    for (k, a) in amp
        .iter_mut()
        .enumerate()
        .take((0.28 * fa / hz).floor() as usize)
    {
        let (mut real, mut imag, mut dc_real, mut dc_imag) = (0., 0., 0., 0.);
        for ((&sample, &h), (c, s)) in x
            .iter()
            .zip(&window)
            .zip(phases(-TAU * hz * (k + 1) as f64 / fa))
        {
            let (u, v) = (h * c, h * s);
            dc_real += u;
            dc_imag += v;
            real += sample * u;
            imag += sample * v;
        }
        *a = 2. * (real - mean * dc_real).hypot(imag - mean * dc_imag) / weight;
    }
    let floor = (3. * noise)
        .max(1e-5)
        .max(0.015 * amp.into_iter().fold(0., f64::max));
    let rel = amp.map(|a| ((a - floor) / (3. * floor)).clamp(0., 1.));
    if rel.iter().filter(|&&r| r > 0.).count() < 2 {
        return None;
    }
    let levels: [f64; 12] =
        std::array::from_fn(|i| 20. * ((i + 1) as f64 * amp[i].max(floor)).log10());
    let center = levels.iter().zip(rel).map(|(l, r)| l * r).sum::<f64>() / rel.iter().sum::<f64>();
    Some(std::array::from_fn(|i| {
        (0.45 * (levels[i] - center) * rel[i]).clamp(-5., 5.)
    }))
}
