//! Isolated planar host adapter. Source ownership starts with the sanitized
//! pre-Attack sample. The monitor receives the post-Attack direct sum for A4.
use super::{Host, Stereo};
use crate::{attack::Attack, filter_bank::BandSplit};

pub struct Stream {
    pub stereo: Stereo,
    split: BandSplit,
    attack: Attack,
    // [raw DI, low pre-swell pair, high pre-swell pair] × two lanes.
    raw: [Box<[f32]>; 6],
    wet: [Box<[f32]>; 2],
}
impl Stream {
    pub fn prepare(fs: f64, capacity: usize) -> Option<Self> {
        if !(1..=8192).contains(&capacity) {
            return None;
        }
        Some(Self {
            stereo: Stereo::prepare(fs)?,
            split: BandSplit::new(fs, capacity, 2)?,
            attack: Attack::new(fs),
            raw: std::array::from_fn(|_| vec![0.; capacity].into()),
            wet: std::array::from_fn(|_| vec![0.; capacity].into()),
        })
    }
    pub fn scratch_bytes(&self) -> [usize; 3] {
        [
            self.split
                .bands
                .iter()
                .flatten()
                .map(|v| v.capacity() * size_of::<f32>())
                .sum(),
            self.raw.iter().map(|v| size_of_val(&**v)).sum(),
            self.wet.iter().map(|v| size_of_val(&**v)).sum(),
        ]
    }
    pub fn process(
        &mut self,
        frames: &[Host],
        input: [&[f32]; 2],
        mut output: [&mut [f32]; 2],
        attack_ms: f64,
    ) -> Result<(), i32> {
        if !attack_ms.is_finite()
            || input.iter().any(|s| s.len() != frames.len())
            || output.iter().any(|s| s.len() != frames.len())
        {
            return Err(23);
        }
        let mut pos = 0;
        while pos < frames.len() {
            let limit = (frames.len() - pos).min(self.split.capacity);
            let n = frames[pos + 1..pos + limit]
                .iter()
                .position(|f| f.reset)
                .map_or(limit, |i| i + 1);
            if frames[pos].reset {
                self.split.states = [[0.; 3]; 2];
                self.attack.reset();
            }
            for (j, src) in input.iter().enumerate() {
                let mut dst = self.raw[j][..n].iter_mut();
                self.split
                    .split_channel_observing(j, &src[pos..pos + n], |x| {
                        *dst.next().unwrap() = x as f32
                    });
                for i in 0..n {
                    self.raw[2 + j][i] = self.split.bands[0][j][i] + self.split.bands[1][j][i];
                    self.raw[4 + j][i] = self.split.bands[2][j][i] + self.split.bands[3][j][i];
                }
            }
            self.attack.process(&mut self.split.bands, 2, n, attack_ms);
            for (i, f) in frames[pos..pos + n].iter().enumerate() {
                let mut host = *f;
                for j in 0..2 {
                    host.pre_swell[j] = f64::from(self.raw[j][i]);
                    host.pre_swell_pairs[j] =
                        [self.raw[2 + j][i], self.raw[4 + j][i]].map(f64::from);
                    host.direct[j] = self.split.bands.iter().map(|b| f64::from(b[j][i])).sum();
                }
                let pair = self.stereo.tick(&host)?;
                for (j, v) in pair.iter().enumerate() {
                    self.wet[j][i] = v.sample;
                }
            }
            for (j, dst) in output.iter_mut().enumerate() {
                dst[pos..pos + n].copy_from_slice(&self.wet[j][..n]);
            }
            pos += n;
        }
        Ok(())
    }
}
