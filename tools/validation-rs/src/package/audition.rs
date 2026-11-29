//! Compare the extracted VST3 with its in-process ABI, retaining raw common-gain audio.
use super::*;
use crate::{observation::float_wav, recordings::read};
const DELIVERED: &str = "build/1.7.0/extracted/ElectroBow.vst3";
const SOURCES: [(&str, &str, usize); 8] = [
    ("low-e-soft", "fsbs-E2_s1_soft_01.wav", 1),
    ("low-e-strong", "fsbs-E2_s1_01.wav", 1),
    ("g3", "techs-P1-132.wav", 1),
    ("upper-register", "techs-P1-132.wav", 4),
    ("bend", "techs-P1-Bendings.wav", 1),
    ("vibrato", "techs-P1-Vibrato.wav", 1),
    ("mute", "techs-P1-PalmMute.wav", 1),
    ("repeated-phrase", "techs-P2-204.wav", 1),
];
pub fn run(dir: &Path) -> Result<Value> {
    let root = Path::new("tools/validation/fixtures/acoustic");
    let host = Host {
        exe: PathBuf::from(crate::integrated::timing::HOST),
        scratch: dir.into(),
        bundle: DELIVERED.into(),
    };
    let image = Path::new(DELIVERED).join("Contents/MacOS/ElectroBow");
    let lib = unsafe { Library::new(&image)? };
    let hash = evidence::digest(&image)?;
    let revision =
        String::from_utf8(check(Command::new("git").args(["rev-parse", "HEAD"]))?.stdout)?;
    fs::copy(root.join("ATTRIBUTION.md"), dir.join("ATTRIBUTION.md"))?;
    let manifest = fs::read_to_string(root.join("SHA256SUMS"))?;
    let settings = Controls([50., 1., 0.5, 0.5, 0.5, 0.5]);
    let mut rows = Vec::new();
    for (name, file, stride) in SOURCES {
        let source = root.join(file);
        let digest = evidence::digest(&source)?;
        ensure(
            manifest
                .lines()
                .any(|l| l == format!("{digest}  {}", source.display())),
            "DI source identity",
        )?;
        let (rate, data) = read(&source)?;
        let mut di: Vec<f32> = data.iter().step_by(stride).map(|&x| x as f32).collect();
        if name == "repeated-phrase" {
            let note = di.clone();
            di.truncate(rate as usize / 2);
            di.extend(&note[..rate as usize / 3]);
            di.extend_from_slice(&note);
        }
        di.resize(di.len() + (1.3 * f64::from(rate)) as usize, 0.);
        let rate = rate as usize;
        let wet = host.render(rate, 1, 127, settings, &di, None)?;
        let state = dir.canonicalize()?.join("recall.bin");
        if name == "g3" {
            let saved = host.render(rate, 1, 17, settings, &di, Some(("save", &state)))?;
            let recalled = host.render(rate, 1, 1024, NEUTRAL, &di, Some(("load", &state)))?;
            ensure(
                max_difference(&saved, &recalled)? <= 1e-6 && max_difference(&saved, &wet)? <= 1e-6,
                "packaged recall/partition",
            )?;
            let legacy = Host {
                bundle: "build/stage-11-12/baseline-1.6.0/ElectroBow.vst3".into(),
                ..host.clone()
            };
            let old = legacy.render(rate, 1, 127, settings, &di, None)?;
            fs::write(dir.join("g3-1.6.0.wav"), float_wav(rate as u32, &old))?;
            ensure(
                max_difference(&wet, &old)? > 0.01,
                "packaged physical/legacy distinction",
            )?;
        }
        let independent = abi(&lib, rate, &di, 1, settings, true)?;
        let error = max_difference(&wet, &independent)?;
        let peak = wet.iter().map(|x| x.abs()).fold(0., f32::max);
        ensure(
            peak <= 0.980001
                && error <= 1e-6
                && max_difference(&wet, &di)? > 0.001
                && wet[wet.len() - rate / 30..].iter().all(|&v| v == 0.),
            "packaged DI delivery",
        )?;
        for (suffix, samples) in [("DI", &di), ("1.7.0", &wet)] {
            fs::write(
                dir.join(format!("{name}-{suffix}.wav")),
                float_wav(rate as u32, samples),
            )?;
        }
        rows.push(json!({"excerpt":name,"source":file,"sha256":digest,"sample_rate":rate,"source_stride":stride,"delivered_peak":peak,"abi_max_difference":error}));
    }
    let result = json!({"version":"1.7.0","revision":revision.trim(),"bundle":DELIVERED,"binary_sha256":hash,"controls_attack_character_noise_saturation_movement_out":settings.0,"host_block":127,"audio":"Mono IEEE float, unity source gain, 1.3 s appended silence. Upper-register plays the G3 excerpt at 4x speed. Repeated phrase retriggers the recorded G3. Technique names are source labels. Human audition pending.","excerpts":rows});
    evidence::atomic(&dir.join("manifest.json"), &result)?;
    Ok(result)
}

pub fn grade(dir: &Path, v: &Value) -> Result<()> {
    let manifest: Value = serde_json::from_slice(&fs::read(dir.join("manifest.json"))?)?;
    ensure(
        manifest == *v
            && v["version"] == "1.7.0"
            && v["host_block"] == 127
            && v["controls_attack_character_noise_saturation_movement_out"]
                == json!([50., 1., 0.5, 0.5, 0.5, 0.5]),
        "audition controls/manifest",
    )?;
    let root = Path::new("tools/validation/fixtures/acoustic");
    ensure(
        evidence::digest(&root.join("ATTRIBUTION.md"))?
            == evidence::digest(&dir.join("ATTRIBUTION.md"))?,
        "fixture credits",
    )?;
    let excerpts = v["excerpts"].as_array().ok_or("audition inventory")?;
    ensure(excerpts.len() == SOURCES.len(), "audition count")?;
    for (r, (name, file, stride)) in excerpts.iter().zip(SOURCES) {
        ensure(
            r["excerpt"] == name
                && r["source"] == file
                && r["source_stride"] == stride
                && r["sha256"] == evidence::digest(&root.join(file))?,
            "audition source identity",
        )?;
        let (rate, di) = read(&dir.join(format!("{name}-DI.wav")))?;
        let (wet_rate, wet) = read(&dir.join(format!("{name}-1.7.0.wav")))?;
        let peak = wet.iter().map(|v| v.abs()).fold(0., f64::max);
        ensure(
            wet_rate == rate
                && r["sample_rate"] == rate
                && wet.len() == di.len()
                && wet.len() > rate as usize
                && wet.iter().all(|x| x.is_finite())
                && di.iter().all(|x| x.is_finite())
                && r["delivered_peak"] == peak
                && peak <= 0.980001
                && wet[wet.len() - rate as usize / 30..]
                    .iter()
                    .all(|&x| x == 0.)
                && r["abi_max_difference"]
                    .as_f64()
                    .is_some_and(|e| (0. ..=1e-6).contains(&e)),
            "audition delivery measurements",
        )?;
        if name == "g3" {
            let (old_rate, old) = read(&dir.join("g3-1.6.0.wav"))?;
            ensure(
                old_rate == rate
                    && old.len() == di.len()
                    && old.iter().zip(&wet).any(|(a, b)| (a - b).abs() > 0.01),
                "audition previous version",
            )?;
        }
    }
    Ok(())
}
