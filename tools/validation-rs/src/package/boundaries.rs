//! Neutral, fallback and control corners on the freshly extracted VST3.
use super::*;

const RATES: [usize; 13] = [
    1000, 2000, 4000, 8000, 22050, 32000, 44100, 48000, 88200, 96000, 176400, 192000, 384000,
];
pub fn run(dir: &Path) -> Result<Value> {
    let bundle = Path::new("build/1.7.0/extracted/ElectroBow.vst3");
    let host = Host {
        exe: crate::integrated::timing::HOST.into(),
        scratch: dir.into(),
        bundle: bundle.into(),
    };
    let image = bundle.join("Contents/MacOS/ElectroBow");
    let lib = unsafe { Library::new(&image)? };
    let legacy = Host {
        bundle: "build/stage-11-12/baseline-1.6.0/ElectroBow.vst3".into(),
        ..host.clone()
    };
    let mut rows = Vec::new();
    for rate in RATES {
        let mono = pluck(rate);
        for channels in [1, 2] {
            let x = if channels == 1 {
                mono.clone()
            } else {
                mono.iter().flat_map(|&v| [v, -v]).collect()
            };
            let direct = host.render(rate, channels, 127, NEUTRAL, &x, None)?;
            let alias = abi(&lib, rate, &x, channels, NEUTRAL, true)?;
            let normal = abi(&lib, rate, &x, channels, NEUTRAL, false)?;
            let errors = [
                max_difference(&direct, &x)?,
                max_difference(&alias, &x)?,
                max_difference(&normal, &x)?,
            ];
            let old = if !(32000..=192000).contains(&rate) {
                let a = host.render(rate, channels, 127, WET, &x, None)?;
                let b = legacy.render(rate, channels, 127, WET, &x, None)?;
                Some(max_difference(&a, &b)?)
            } else {
                None
            };
            rows.push(json!({"rate":rate,"channels":channels,"neutral_errors":errors,"fallback_error":old}));
        }
    }
    let rate = 48000;
    let mut x = Vec::new();
    for i in 0..rate * 3 {
        let y = if i < rate {
            (0.35 * (2. * std::f64::consts::PI * 196. * i as f64 / rate as f64).sin()) as f32
        } else {
            0.
        };
        x.extend([y, -y]);
    }
    let mut corners = Vec::new();
    for c in [
        NEUTRAL,
        WET,
        Controls([0., 1., 0., 0., 0., 0.]),
        Controls([0., 1., 0., 0., 0., 1.]),
        Controls([500., 1., 1., 1., 1., 1.]),
        Controls([500., 0., 1., 1., 1., 1.]),
    ] {
        let wet = host.render(rate, 2, 17, c, &x, None)?;
        let parity = max_difference(&wet, &abi(&lib, rate, &x, 2, c, true)?)?;
        let peak = wet.iter().map(|x| x.abs()).fold(0., f32::max);
        let dc = wet[rate..2 * rate]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| f64::from(p[0]))
            .sum::<f64>()
            / (rate / 2) as f64;
        ensure(wet.iter().all(|v| v.is_finite()), "finite control corner")?;
        corners.push(json!({"settings":c.0,"parity":parity,"peak":peak,"mean_left":dc,"silent_tail":wet[wet.len()-rate/10..].iter().all(|v|*v==0.)}));
    }
    Ok(json!({"binary":evidence::digest(&image)?,"rates":rows,"corners":corners}))
}
pub fn grade(v: &Value) -> Result<()> {
    let rows = v["rates"].as_array().ok_or("package rate measurements")?;
    ensure(rows.len() == 2 * RATES.len(), "package inventory")?;
    for (row, (fs, ch)) in rows
        .iter()
        .zip(RATES.into_iter().flat_map(|f| [(f, 1), (f, 2)]))
    {
        let errors = row["neutral_errors"]
            .as_array()
            .ok_or("neutral measurements")?;
        ensure(
            row["rate"] == fs
                && row["channels"] == ch
                && errors.len() == 3
                && errors
                    .iter()
                    .all(|x| x.as_f64().is_some_and(|v| (0. ..=2e-7).contains(&v)))
                && if (32000..=192000).contains(&fs) {
                    row["fallback_error"].is_null()
                } else {
                    row["fallback_error"] == 0.
                },
            "packaged neutral or legacy fallback",
        )?;
    }
    let corners = v["corners"].as_array().ok_or("package control corners")?;
    ensure(
        corners.len() == 6
            && corners.iter().all(|r| {
                r["silent_tail"] == true
                    && r["parity"]
                        .as_f64()
                        .is_some_and(|v| (0. ..=1e-6).contains(&v))
                    && r["peak"]
                        .as_f64()
                        .is_some_and(|v| (0. ..=0.980001).contains(&v))
                    && r["mean_left"].as_f64().is_some_and(|v| v.abs() < 0.02)
            }),
        "packaged control corners",
    )
}
