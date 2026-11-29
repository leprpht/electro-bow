use super::{prepared::*, projection::*};
use std::f64::consts::LN_10;

#[derive(Clone, Copy, Default)]
pub enum Gesture {
    #[default]
    None,
    Pick(Token),
    Change(Token),
    Mute,
    Hold,
    Compatible,
    Release,
    Timeout,
}
#[derive(Clone, Copy, Default)]
pub struct Events {
    pub generation: u64,
    pub gesture: Gesture,
    pub confirm: Option<(Token, u64)>,
    pub dispose: Option<u64>,
    pub launch: Option<(Token, u64)>,
}
#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Idle,
    Pending,
    Confirmed,
    Active,
    Hold,
}

/// Rolling sum of squared differences for each supported A2 lag. The injected
/// controller supplies pitch. The bounded rebase refreshes one lag per hop.
struct Analysis {
    ring: History,
    difference: Box<[f64]>,
    normalized: Box<[f64]>,
    rebase: usize,
}
impl Analysis {
    fn new(p: &Prepared) -> Self {
        let w = (p.fs / p.a1.decimation as f64 / 65.).ceil() as usize;
        Self {
            ring: History::new(2 * w + 2),
            difference: vec![0.; w + 2].into(),
            normalized: vec![1.; w + 2].into(),
            rebase: 1,
        }
    }
    fn reset(&mut self) {
        self.ring.reset_zero_filled();
        self.difference.fill(0.);
        self.normalized.fill(1.);
        self.rebase = 1;
    }
    fn push(&mut self, x: f64, hop: bool) {
        self.ring.push(x);
        let w = self.difference.len() - 2;
        let tail = self.ring.back(w);
        let mut k = 1;
        while k < self.difference.len() {
            let remaining = self.difference.len() - k;
            let recent = self.ring.descending(k, remaining);
            let expired = self.ring.descending(w + k, remaining);
            let n = recent.len().min(expired.len());
            for ((d, a), b) in self.difference[k..k + n]
                .iter_mut()
                .zip(recent.iter().rev())
                .zip(expired.iter().rev())
            {
                let newest = x - a;
                let oldest = tail - b;
                *d += newest * newest - oldest * oldest;
            }
            k += n;
        }
        if !hop {
            return;
        }
        let k = self.rebase;
        // Walk lag pairs from newest to oldest across ring wraps. The
        // unwritten part of this ring is physically +0 after prepare/reset.
        let mut sum = -0.0;
        let mut i = 0;
        while i < w {
            let a = self.ring.descending(i, w - i);
            let b = self.ring.descending(i + k, w - i);
            let n = a.len().min(b.len());
            for (x, y) in a.iter().rev().zip(b.iter().rev()) {
                let d = x - y;
                sum += d * d;
            }
            i += n;
        }
        self.difference[k] = sum;
        self.rebase = if k == w + 1 { 1 } else { k + 1 };
        {
            let mut sum = 0.;
            for k in 1..self.difference.len() {
                let d = self.difference[k].max(0.);
                sum += d;
                self.normalized[k] = if sum > 1e-12 { k as f64 * d / sum } else { 1. };
            }
        }
    }
}

pub struct Capture {
    pub levels: super::levels::Levels,
    hp: History,
    a1_stage: FirStage,
    i1_stage: FirStage,
    source: History,
    analysis: Analysis,
    prev: f64,
    blocked: f64,
    support: [Option<Support>; 24],
    last: Option<Support>,
    phase: Phase,
    owner: Option<Token>,
    anchor: u64,
    through: u64,
    // The accepted source serial is monotone for the prepared lane lifetime.
    serial: u64,
    pub live: Option<(Token, u64)>,
    last_epoch: u64,
    job: Option<Job>,
    completed: Option<Completed>,
    pub published: Option<Feature>,
    pub held: Option<Feature>,
    pub target: [f64; 12],
    pub last_window: Option<(u64, i128, u64)>,
}
impl Capture {
    pub fn new(p: &Prepared) -> Self {
        Self {
            levels: Default::default(),
            a1_stage: FirStage::default(),
            i1_stage: FirStage::default(),
            hp: History::new(32 * p.a1.decimation + 1),
            source: History::new(p.window_max + p.hop / p.i1.decimation + 2),
            analysis: Analysis::new(p),
            prev: 0.,
            blocked: 0.,
            support: [None; 24],
            last: None,
            phase: Phase::Idle,
            owner: None,
            anchor: 0,
            through: 0,
            serial: 0,
            live: None,
            last_epoch: 0,
            job: None,
            completed: None,
            published: None,
            held: None,
            target: [0.; 12],
            last_window: None,
        }
    }
    pub fn heap_bytes(&self) -> usize {
        self.hp.bytes()
            + self.source.bytes()
            + self.analysis.ring.bytes()
            + size_of_val(&*self.analysis.difference)
            + size_of_val(&*self.analysis.normalized)
    }
    pub fn reset(&mut self) {
        self.retire();
        self.hp.reset();
        self.a1_stage.target = 0;
        self.i1_stage.target = 0;
        self.source.reset();
        self.analysis.reset();
        self.levels = Default::default();
        self.prev = 0.;
        self.blocked = 0.;
        self.last_epoch = 0;
    }
    pub fn retire(&mut self) {
        self.clear_acquisition();
        self.live = None;
        self.set_held(None);
    }
    fn set_held(&mut self, f: Option<Feature>) {
        self.held = f;
        self.target = f.map_or([0.; 12], |f| f.db.map(|x| (LN_10 * x / 20.).exp_m1()));
    }
    fn cancel(&mut self) {
        self.job = None;
        self.completed = None;
    }
    fn clear_acquisition(&mut self) {
        self.owner = None;
        self.phase = Phase::Idle;
        self.published = None;
        self.cancel();
        self.support.fill(None);
        self.last = None;
        self.last_window = None;
    }
    pub fn condition(&mut self, p: &Prepared, age: u64, x: f64, bands: [f64; 2]) {
        let next = age + 1;
        self.blocked = p.hp * (self.blocked + x - self.prev);
        self.levels.push(p, age, x, self.blocked, bands);
        self.prev = x;
        self.hp.push(self.blocked);
        if let Some(x) = p.a1.tick(&self.hp, age, &mut self.a1_stage) {
            self.analysis.push(x, next.is_multiple_of(p.a2_hop as u64));
        }
        if let Some(x) = p.i1.tick(&self.hp, age, &mut self.i1_stage) {
            self.source.push(x);
        }
    }
    pub fn update(&mut self, p: &Prepared, clock: super::Clock, frame: &super::Controller) {
        let super::Clock {
            generation,
            tick,
            origin,
        } = clock;
        let age = tick - origin;
        let e = if frame.events.generation == generation {
            frame.events
        } else {
            Events::default()
        };
        match e.gesture {
            Gesture::Pick(token) | Gesture::Change(token)
                if token.generation == generation && token.serial > self.serial =>
            {
                self.clear_acquisition();
                self.owner = Some(token);
                self.phase = Phase::Pending;
                self.serial = token.serial;
                self.anchor = tick;
            }
            Gesture::Mute | Gesture::Release | Gesture::Timeout => self.clear_acquisition(),
            Gesture::Hold if self.live.is_some_and(|(t, _)| Some(t) == self.owner) => {
                self.phase = Phase::Hold;
                self.cancel();
            }
            Gesture::Compatible if self.live.is_some_and(|(t, _)| Some(t) == self.owner) => {
                self.phase = Phase::Active
            }
            _ => {}
        }
        if (self.phase == Phase::Pending && tick - self.anchor >= p.acquisition_expiry_ticks)
            || (self.phase == Phase::Confirmed && tick > self.through)
        {
            self.clear_acquisition();
        }
        if (age + 1).is_multiple_of(p.a2_hop as u64) {
            self.last = frame
                .support
                .filter(|s| s.tick == tick && self.owner.is_some_and(|o| s.good(o)));
            self.support[((age / p.a2_hop as u64) % 24) as usize] = self.last;
            let hz = self
                .job
                .as_ref()
                .map(|j| j.frame.hz)
                .or_else(|| self.completed.as_ref().map(|c| c.hz));
            if self
                .last
                .is_none_or(|s| hz.is_some_and(|f| !s.matches(s.owner, f)))
            {
                self.cancel();
            }
        }
        if let Some((token, through)) = e.confirm
            && self.owner == Some(token)
            && self.phase == Phase::Pending
            && self.last.is_some_and(|s| s.good(token))
            && through >= tick
        {
            self.phase = Phase::Confirmed;
            self.through = through;
        }
        let mut launch = e.launch;
        if let Some(old) = e.dispose {
            if self.live.is_some_and(|(_, id)| id == old) && frame.energy == 0. {
                if self.owner == self.live.map(|(t, _)| t) {
                    self.clear_acquisition();
                }
                self.live = None;
                self.set_held(None);
            } else {
                launch = None;
            }
        }
        if let Some((token, id)) = launch
            && self.phase == Phase::Confirmed
            && self.owner == Some(token)
            && self.live.is_none()
            && id > self.last_epoch
            && frame.energy == 0.
        {
            self.live = Some((token, id));
            self.last_epoch = id;
            self.phase = Phase::Active;
            self.published = self
                .published
                .filter(|f| tick - f.snapshot <= 2 * p.hop as u64);
            self.set_held(self.published);
        }
        if (age + 1).is_multiple_of(p.hop as u64) {
            if frame.identity_stamp != Some((generation, tick)) {
                self.cancel();
                return;
            }
            if let Some(c) = self.completed.take()
                && Some(c.feature.owner) == self.owner
                && tick - c.feature.snapshot == p.hop as u64
                && self.last.is_some_and(|s| s.matches(c.feature.owner, c.hz))
            {
                let mut feature = c.feature;
                let old = self.published.map_or([0.; 12], |f| f.db);
                feature.db = std::array::from_fn(|k| old[k] + c.alpha * (feature.db[k] - old[k]));
                self.published = Some(feature);
                if self.phase == Phase::Active {
                    self.set_held(Some(feature));
                }
            }
            self.job = None;
            if let Some(s) = self.last
                && matches!(
                    self.phase,
                    Phase::Pending | Phase::Confirmed | Phase::Active
                )
            {
                self.snapshot(p, clock, s);
            }
        }
        if let Some(j) = &mut self.job {
            j.advance(p, &self.source, tick);
            if j.cursor == j.count {
                self.completed = j.finish(p);
                self.job = None;
            }
        }
    }
    fn snapshot(&mut self, p: &Prepared, clock: super::Clock, s: Support) {
        let count = (4. * p.source_rate / s.hz).round() as usize;
        let d = p.i1.decimation as u64;
        let span = (count as u64 - 1) * d;
        let Some(raw) = clock.tick.checked_sub(span + 32 * d) else {
            return;
        };
        if raw < self.anchor || raw < clock.origin || self.source.valid < count {
            return;
        }
        let center = raw + 16 * d;
        if center - self.anchor < (0.025 * p.fs).ceil() as u64 {
            return;
        }
        let hop = p.a2_hop as u64;
        let first = (center - clock.origin + 1) / hop;
        let last = (clock.tick - clock.origin + 1) / hop;
        if first == 0
            || last - first >= 24
            || !(first..=last).all(|n| {
                self.support[((n - 1) % 24) as usize].is_some_and(|f| {
                    f.tick == clock.origin + (n * hop - 1) && f.matches(s.owner, s.hz)
                })
            })
        {
            return;
        }
        self.last_window = Some((
            raw,
            i128::from(center) + i128::from(clock.tick - 16 * d),
            clock.tick,
        ));
        self.job = Some(Job::new(p, s, clock.tick, count));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_invalidates_only_owned_stages() {
        let p = Prepared::new(192000.).unwrap();
        let mut lanes = [Capture::new(&p), Capture::new(&p)];
        for age in 0..23 {
            for (j, lane) in lanes.iter_mut().enumerate() {
                lane.condition(&p, age, (age + j as u64) as f64, [0.; 2]);
            }
        }
        lanes[0].reset();
        assert_eq!([lanes[0].a1_stage.target, lanes[0].i1_stage.target], [0; 2]);
        assert_eq!(
            [lanes[1].a1_stage.target, lanes[1].i1_stage.target],
            [23; 2]
        );
        lanes[1].retire();
        assert_eq!(
            [lanes[1].a1_stage.target, lanes[1].i1_stage.target],
            [23; 2]
        );
    }

    #[test]
    fn lag_words_match_chronological_zero_fill() {
        for fs in [32000., 44100., 55999.875, 192000.] {
            let p = Prepared::new(fs).unwrap();
            let mut analysis = Analysis::new(&p);
            let w = (p.fs / p.a1.decimation as f64 / 65.).ceil() as usize;
            for pass in 0..2 {
                analysis.reset();
                let mut samples = Vec::new();
                let mut difference = vec![0.; w + 2];
                let mut normalized = vec![1.; w + 2];
                let mut rebase = 1;
                // Visit every rebase lag across multiple wraps and resets.
                for i in 0..4 * (w + 2) {
                    let x = match i % 7 {
                        0 => -0.,
                        1 => f64::from_bits(1),
                        _ => (i as f64 * 0.715 + f64::from(pass)).sin(),
                    };
                    samples.push(x);
                    let back = |k| i.checked_sub(k).map_or(0., |j| samples[j]);
                    let hop = i % 3 == 0;
                    for (k, d) in difference.iter_mut().enumerate().skip(1) {
                        let a = x - back(k);
                        let b = back(w) - back(w + k);
                        *d += a * a - b * b;
                    }
                    if hop {
                        difference[rebase] = (0..w)
                            .map(|j| {
                                let d = back(j) - back(j + rebase);
                                d * d
                            })
                            .sum();
                        rebase = rebase % (w + 1) + 1;
                        let mut sum = 0.;
                        for k in 1..w + 2 {
                            let d = difference[k].max(0.);
                            sum += d;
                            normalized[k] = if sum > 1e-12 { k as f64 * d / sum } else { 1. };
                        }
                    }
                    analysis.push(x, hop);
                    assert_eq!(analysis.rebase, rebase);
                    for (actual, expected) in analysis
                        .difference
                        .iter()
                        .zip(&difference)
                        .chain(analysis.normalized.iter().zip(&normalized))
                    {
                        assert_eq!(actual.to_bits(), expected.to_bits());
                    }
                }
            }
        }
    }
}
