//! Resident planar samples. Padding allows the interpolation filter to read
//! continuously through either endpoint without wrapping across a file seam.
use std::sync::OnceLock;

const TAPS: usize = 32;
const PHASES: usize = 256;
const BANDS: usize = 49;
pub struct Sample {
    pub rate: f64,
    pub frames: usize,
    pub channels: usize,
    data: Vec<f32>,
}
impl Sample {
    pub fn new(rate: f64, frames: u64, channels: i32) -> Option<Self> {
        if !(4000.0..=384000.).contains(&rate) || !(1..=2).contains(&channels) || frames == 0 {
            return None;
        }
        let frames = usize::try_from(frames).ok()?;
        let count = frames
            .checked_add(2 * TAPS)?
            .checked_mul(channels as usize)?;
        let mut data = Vec::new();
        data.try_reserve_exact(count).ok()?;
        data.resize(count, 0.);
        Some(Self {
            rate,
            frames,
            channels: channels as usize,
            data,
        })
    }

    fn channel_start(&self, ch: usize) -> Option<usize> {
        (ch < self.channels).then(|| ch * (self.frames + 2 * TAPS) + TAPS)
    }

    /// The decoder holds both plane pointers while filling disjoint channels.
    /// Vec::as_mut_ptr avoids reborrowing the whole allocation on the next lookup.
    pub fn channel_ptr(&mut self, ch: usize) -> Option<*mut f32> {
        let start = self.channel_start(ch)?;
        Some(self.data.as_mut_ptr().wrapping_add(start))
    }

    #[cfg(test)]
    pub fn channel_mut(&mut self, ch: usize) -> Option<&mut [f32]> {
        let start = self.channel_start(ch)?;
        Some(&mut self.data[start..start + self.frames])
    }

    /// Reads a stereo frame at a position in source frames. Mono produces the
    /// same value in both lanes. An absent filter selects the integer-frame path.
    #[inline]
    pub fn read(&self, pos: f64, table: Option<&Band>) -> [f32; 2] {
        let index = (pos as usize).min(self.frames - 1) + TAPS;
        let stride = self.frames + 2 * TAPS;
        let at = |i| {
            let value: f32 = match table {
                // Starts are quantized to source frames; equal-rate playback stays integral.
                None => self.data[i],
                Some(band) => {
                    let phase = ((pos.fract() * PHASES as f64) as usize).min(PHASES - 1);
                    let first = i - (TAPS / 2 - 1);
                    // Independent lanes let the compiler vectorize the filter
                    // without relaxing IEEE arithmetic for the entire engine.
                    let mut sum = [0_f32; 4];
                    for (samples, coefficients) in self.data[first..first + TAPS]
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .zip(band[phase].as_chunks::<4>().0)
                    {
                        for i in 0..4 {
                            sum[i] += samples[i] * coefficients[i];
                        }
                    }
                    sum.into_iter().sum()
                }
            };
            if value.is_finite() {
                value.clamp(-8., 8.)
            } else {
                0.
            }
        };
        let left = at(index);
        [
            left,
            if self.channels == 1 {
                left
            } else {
                at(index + stride)
            },
        ]
    }
}

pub type Band = [[f32; TAPS]; PHASES];
/// Shared immutable polyphase filters are first built during engine creation.
/// Downsampling selects the next lower cutoff (eighth-octave spacing) to
/// suppress images above the host Nyquist frequency. There is no callback init.
pub fn filters() -> &'static [Band] {
    static TABLES: OnceLock<Vec<Band>> = OnceLock::new();
    TABLES.get_or_init(|| {
        (0..BANDS)
            .map(|band| {
                let cutoff = 2.0_f64.powf(-(band as f64) / 8.) * 0.96;
                std::array::from_fn(|p| {
                    let frac = p as f64 / PHASES as f64;
                    let mut kernel: [f32; TAPS] = std::array::from_fn(|i| {
                        let x = i as f64 - (TAPS / 2 - 1) as f64 - frac;
                        let angle = std::f64::consts::PI * x;
                        let sinc = if x == 0. {
                            cutoff
                        } else {
                            (cutoff * angle).sin() / angle
                        };
                        let window = 0.42
                            + 0.5 * (angle / (TAPS as f64 / 2.)).cos()
                            + 0.08 * (2. * angle / (TAPS as f64 / 2.)).cos();
                        (sinc * window) as f32
                    });
                    let sum: f32 = kernel.iter().sum();
                    for k in &mut kernel {
                        *k /= sum;
                    }
                    kernel
                })
            })
            .collect()
    })
}

/// Chooses a filter for the number of source frames advanced per host frame.
/// Unity step uses direct reads. Downsampling rounds toward a lower cutoff,
/// bounded by the lowest available band.
pub fn select_filter(tables: &'static [Band], step: f64) -> Option<&'static Band> {
    if step == 1. {
        return None;
    }
    let band = (8. * step.log2()).ceil().max(0.) as usize;
    Some(&tables[band.min(tables.len() - 1)])
}
