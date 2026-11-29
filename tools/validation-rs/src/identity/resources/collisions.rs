//! Registered Review 9 coincidences at 192 kHz. Alternate parallel and
//! one-sample-staggered launches, then reset during the left lane's fade.
use super::*;

pub(super) const PERIOD: u64 = 7401;
pub(super) fn host(t: u64) -> Host {
    let g = t / PERIOD;
    let origin = g * PERIOD;
    let age = t - origin;
    let mut h = frame(t, origin, g, 192000., 960);
    let a = Token {
        generation: g,
        serial: 2 * g + 1,
    };
    let b = Token {
        generation: g,
        serial: 2 * g + 2,
    };
    for (j, f) in h.lanes.iter_mut().enumerate() {
        f.hz = 800.;
        f.receipt = Update::Keep;
        f.events.launch = None;
        f.events.confirm = None;
        if let Some(r) = &mut f.support {
            r.hz = 800.;
            r.owner = if age < 5800 { a } else { b };
        }
        if age == 1919 {
            f.events.confirm = Some((a, t + 1));
        }
        let at = if g % 2 == 1 && j == 1 { 1919 } else { 1920 };
        if age == at {
            f.events.launch = Some((a, 1));
            f.energy = 0.;
            f.receipt = Update::Grant(Receipt {
                generation: g,
                epoch: 1,
                rate: 192000.,
                issued: t,
                through: u64::MAX,
                ranges: [[65., 1320.], [0., 0.16], [0., 1.], [0., 1.]],
            });
        }
        if age == 5800 {
            f.events.gesture = Gesture::Change(b);
        }
        if age == 6719 {
            f.events.dispose = Some(1);
            f.events.confirm = Some((b, t));
            f.events.launch = Some((b, 2));
            f.energy = 0.;
        }
        if age == 7319 && j == 0 {
            f.signed_gain = f64::INFINITY;
        }
    }
    h
}
pub(super) const NAMES: [&str; 8] = [
    "reset during fade",
    "single launch / A2",
    "dual launch",
    "ordinary",
    "dual FIR / A2 lags",
    "close / trial / A2",
    "dual close / A2",
    "dual replacement / A2",
];
pub(super) fn observed(t: u64, s: &Stereo) -> Result<Option<&'static str>> {
    let age = t % PERIOD;
    let stagger = (t / PERIOD) % 2 == 1;
    let [l, r] = &s.lanes;
    let (name, actual) = match age {
        0 if t > 0 => (
            NAMES[0],
            s.clock.origin == t && l.capture.live.is_none() && r.capture.live.is_none(),
        ),
        1919 if stagger => (
            NAMES[1],
            l.capture.live.is_none() && r.capture.live.is_some(),
        ),
        1920 if !stagger => (
            NAMES[2],
            l.capture.live.is_some() && r.capture.live.is_some(),
        ),
        3199 => (
            NAMES[3],
            l.capture.live.is_some() && r.capture.live.is_some(),
        ),
        3239 => (
            NAMES[4],
            l.capture.live.is_some() && r.capture.live.is_some(),
        ),
        3839 if stagger => (NAMES[5], l.observation.closed && r.observation.trial == 0),
        3839 => (NAMES[6], l.observation.closed && r.observation.closed),
        6719 => (
            NAMES[7],
            s.lanes
                .iter()
                .all(|l| l.capture.live.is_some_and(|(_, id)| id == 2)),
        ),
        7319 => (
            "late signed fault / FIR",
            l.fault == Some(22) && r.capture.live.is_some(),
        ),
        _ => return Ok(None),
    };
    ensure(actual, "actual collision coverage")?;
    Ok(Some(name))
}

// The reset schedule repeats every two physical generations. Verify both
// parities against real transactions before using the schedule outside the timer.
pub(super) fn calendar() -> Result<Vec<Option<&'static str>>> {
    let mut stream = Stereo::prepare(192000.).unwrap();
    let mut events = vec![None; (2 * PERIOD) as usize];
    for t in 0..3 * PERIOD {
        stream
            .tick(&host(t))
            .map_err(|site| format!("collision replay {t} site {site}"))?;
        if t >= PERIOD {
            events[(t % (2 * PERIOD)) as usize] = observed(t, &stream)?;
        }
    }
    Ok(events)
}
