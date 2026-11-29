mod audio;
mod contact;
mod electrical;
mod evidence;
mod guide;
mod identity;
mod integrated;
mod mutations;
mod numerics;
mod observation;
mod package;
mod pitch;
mod process;
mod publication;
mod qualification;
mod recordings;
mod replay;
mod ring;
#[path = "../source_identity.rs"]
mod source_identity;
use serde_json::{Value, json};
use std::{
    env,
    path::{Path, PathBuf},
    process::ExitCode,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn ensure(condition: bool, message: &str) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(message.to_string().into())
    }
}
const SUITES: &[&str] = &[
    "fixtures",
    "recordings",
    "repeatability",
    "recording-controls",
    "contact",
    "pitch",
    "pitch-final",
    "integrated-engine",
    "integrated-acoustic",
    "integrated-package",
    "integrated-audition",
    "integrated-performance",
    "integrated-stress",
    "pitch-compare",
    "ring",
    "guide",
    "guide-negative",
    "guide-compare",
    "regression",
    "differential",
    "qualification",
    "mutations",
    "contact-mutants",
    "i1-bank-compare",
    "i1-qr",
    "i1-layout",
    "i1-clock",
    "i1-events",
    "i1-evidence",
    "i1-transaction-mutants",
    "i1-clock-compare",
    "i1-stationary-compare",
    "i1-motion-compare",
    "i1-integrity",
    "research-observation",
    "research-observation-compare",
    "i1-artifacts",
    "i1-study-controls",
    "i1-retirement",
    "i1-joined-motion",
    "i1-stream-compare",
    "i1-uneven",
    "i1-faults",
    "i1-study",
    "i1-study-compare",
    "i1-stereo",
    "i1-sources",
    "i1-listening",
    "i1-path-mutants",
    "i1-capture",
    "i1-review82",
    "i1-production-numerics",
    "i1-production-qualification",
    "i1-production-stress",
    "i1-production-denormal",
    "i1-production-audio",
    "i1-production-controls",
    "i1-production-mutants",
    "i1-production-memory",
    "i1-production-probe",
    "i1-production-timing",
    "i1-contract",
    "signed-compare",
    "i1-motion",
    "i1-stationary",
    "o2-carrier",
    "o2-bench",
    "o2-acoustic",
    "o2-acoustic-compare",
    "o2-sweep",
    "o2-records",
    "o2-qualification",
    "o2-electrical-compare",
    "o2-mutants",
    "o2-timing",
    "o1-state",
    "o1-replay",
    "o1-compare",
    "native",
    "package",
    "package-legacy",
    "compare",
];
const DEFAULT_OUT: &str = "build/validation-migration/rust";

fn execute(suite: &str, dir: &Path, reference: &Path) -> Result<Value> {
    match suite {
        "repeatability" => recordings::scoring::run(dir, reference),
        "recordings" => recordings::preflight(dir, reference),
        "recording-controls" => recordings::controls(dir),
        "fixtures" => audio::fixtures(),
        "mutations" => mutations::run(dir),
        "contact-mutants" => contact::controls::mutants(dir),
        "o1-state" => mutations::state_parity(dir),
        "native" => process::native(dir),
        "package" => package::run(dir),
        "package-legacy" => package::legacy(dir),
        "signed-compare" => identity::deadlines::signed(reference),
        "i1-production-numerics" => identity::production::numerics(dir),
        "i1-production-qualification" => qualification::production(dir, reference),
        "i1-production-stress" => identity::resources::stress(dir),
        "i1-production-denormal" => identity::resources::denormal(dir),
        "i1-production-audio" => identity::production::listening(dir),
        "i1-production-controls" => identity::production::controls(dir),
        "i1-production-mutants" => identity::transaction_mutants::production(dir),
        "i1-production-memory" => identity::resources::memory(),
        "i1-production-probe" => identity::resources::timing_probe(dir),
        "i1-production-timing" => identity::resources::timing(dir),
        "i1-contract" => identity::stereo::qualify(dir),
        "i1-review82" => identity::deadlines::run(dir),
        "i1-capture" => identity::capture::run(),
        "i1-path-mutants" => identity::paths::run(dir),
        "i1-listening" => identity::listening::run(
            dir,
            dir.parent().and_then(Path::parent).ok_or("suite root")?,
        ),
        "i1-sources" => identity::sources::run(dir),
        "i1-motion-compare" => identity::motion_report::compare(
            reference,
            dir.parent().and_then(Path::parent).ok_or("suite root")?,
        ),
        "i1-integrity" => {
            identity::integrity::run(dir.parent().and_then(Path::parent).ok_or("suite root")?)
        }
        "research-observation" => observation::research::run(dir),
        "research-observation-compare" => observation::research::compare(
            reference,
            dir.parent().and_then(Path::parent).ok_or("suite root")?,
        ),
        "i1-study-controls" => {
            identity::study_controls::run(dir.parent().and_then(Path::parent).ok_or("suite root")?)
        }
        "i1-artifacts" => {
            identity::artifacts::inventory(dir.parent().and_then(Path::parent).ok_or("suite root")?)
        }
        "i1-retirement" => identity::stereo::retirement(dir),
        "i1-joined-motion" => identity::stereo::joined_motion(
            dir,
            dir.parent().and_then(Path::parent).ok_or("suite root")?,
        ),
        "i1-stream-compare" => identity::stereo::stream_compare(
            reference,
            dir.parent().and_then(Path::parent).ok_or("suite root")?,
        ),
        "i1-uneven" => identity::stereo::uneven(dir),
        "i1-faults" => identity::stereo::faults(dir),
        "i1-study" => identity::study::run(dir),
        "i1-study-compare" => identity::study::differential(
            reference,
            dir.parent().and_then(Path::parent).ok_or("suite root")?,
        ),
        "i1-stereo" => identity::stereo::run(dir),
        "i1-transaction-mutants" => identity::transaction_mutants::run(dir),
        "i1-evidence" => identity::evidence_controls::run(
            dir.parent().and_then(Path::parent).ok_or("suite root")?,
        ),
        "i1-events" => identity::clock::event_controls(),
        "i1-clock" => identity::clock::run(dir, None),
        "i1-stationary-compare" => identity::sweeps::differential(
            reference,
            dir.parent().and_then(Path::parent).ok_or("suite root")?,
        ),
        "i1-clock-compare" => identity::clock::run(dir, Some(reference)),
        "i1-layout" => identity::layout::run(),
        "i1-qr" => identity::qr::run(dir),
        "i1-motion" => identity::motion::run(dir),
        "i1-stationary" => identity::stationary::run(dir),
        "o2-records" => electrical::records::run(dir),
        "o2-sweep" => electrical::sweep::run(dir),
        "o2-electrical-compare" => electrical::aggregate::differential(
            reference,
            dir.parent().and_then(Path::parent).ok_or("suite root")?,
        ),
        "o2-acoustic-compare" => electrical::acoustic::differential(
            reference,
            dir.parent()
                .and_then(Path::parent)
                .ok_or("suite output root")?,
        ),
        "o2-acoustic" => electrical::acoustic::run(dir),
        "o2-bench" => electrical::bench(dir),
        "o2-carrier" => electrical::carrier::run(dir),
        "o2-mutants" => electrical::mutants(dir),
        "o2-timing" => electrical::timing(dir),
        "i1-bank-compare" => identity::compare(reference),
        "o1-compare" => observation::measures::differential(
            reference,
            dir.parent().and_then(Path::parent).ok_or("suite root")?,
        ),
        "o1-replay" => observation::run(dir),
        "contact" => contact::run(dir, None),
        "integrated-performance" | "integrated-stress" => {
            integrated::timing::run(dir, suite == "integrated-stress")
        }
        "integrated-package" => package::boundaries::run(dir),
        "integrated-audition" => package::audition::run(dir),
        "integrated-acoustic" => integrated::acoustic::run(dir),
        "integrated-engine" => integrated::run(dir),
        "pitch-final" => pitch::final_a2::run(dir),
        "pitch" => pitch::run(dir),
        "pitch-compare" => pitch::differential(dir, reference),
        "guide-compare" => guide::differential(
            reference,
            dir.parent()
                .and_then(Path::parent)
                .ok_or("suite output root")?,
        ),
        "regression" | "qualification" | "differential" | "o2-qualification" => qualification::run(
            dir,
            reference,
            suite == "qualification",
            matches!(suite, "differential" | "qualification"),
            suite == "o2-qualification",
        ),
        "guide-negative" => guide::negative(dir),
        "guide" => guide::run(dir),
        "ring" => ring::run(dir, None),
        "compare" => Ok(
            json!({"fixtures":audio::fixtures()?,"numerics":numerics::differential(reference)?,"contact":contact::run(dir,Some(reference))?,"ring":ring::run(dir,Some(reference))?}),
        ),
        _ => Err(format!("unknown suite {suite}").into()),
    }
}
fn run() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let suite = args.first().map(String::as_str).unwrap_or("help");
    if suite == "i1-bank-stream" {
        ensure(args.len() == 2, "i1-bank-stream <rate>")?;
        return identity::stream(args[1].parse()?);
    }
    if matches!(suite, "list" | "help" | "--help") {
        println!(
            "{}\ninspect <suite>\ninspect-candidate\ncompare [reference-dir]",
            SUITES.join("\n")
        );
        return Ok(());
    }
    let root = PathBuf::from(
        env::var_os("ELECTROBOW_VALIDATION_OUT").unwrap_or_else(|| DEFAULT_OUT.into()),
    );
    if suite == "inspect-candidate" {
        ensure(
            args.len() == 1,
            "inspect-candidate takes the configured evidence root",
        )?;
        let report = integrated::review::inspect(&root)?;
        println!("{}", serde_json::to_string_pretty(&report)?);
        return ensure(
            report["all_measured_suites_passed"] == true,
            "candidate has failed measured suites",
        );
    }
    if suite == "artifact" {
        ensure(
            args.len() == 3 && SUITES.contains(&args[1].as_str()),
            "artifact <suite> <relative filename>",
        )?;
        println!(
            "{}",
            publication::current_artifact(&root, &args[1], &args[2])?.display()
        );
        return Ok(());
    }
    if suite == "inspect" {
        ensure(
            args.len() == 2 && SUITES.contains(&args[1].as_str()),
            "inspect requires a suite name",
        )?;
        let report = publication::inspect(&root.join(&args[1]), &args[1])?;
        println!("{}", serde_json::to_string_pretty(&report)?);
        return ensure(report["status"] == "passed", "suite lacks completed pass");
    }
    ensure(
        SUITES.contains(&suite),
        "unknown validation suite (use list)",
    )?;
    ensure(
        (args.len() == 1 && !matches!(suite, "recordings" | "repeatability"))
            || (matches!(
                suite,
                "compare"
                    | "pitch-compare"
                    | "recordings"
                    | "repeatability"
                    | "i1-stationary-compare"
                    | "i1-clock-compare"
                    | "i1-study-compare"
                    | "i1-stream-compare"
                    | "i1-motion-compare"
                    | "research-observation-compare"
                    | "o1-compare"
                    | "guide-compare"
                    | "o2-electrical-compare"
                    | "o2-acoustic-compare"
                    | "signed-compare"
                    | "i1-bank-compare"
                    | "qualification"
                    | "i1-production-qualification"
                    | "differential"
            ) && args.len() == 2),
        "unexpected argument",
    )?;
    let reference = PathBuf::from(
        args.get(1)
            .map_or("build/validation-migration/reference", String::as_str),
    );
    publication::run(suite, &root, |dir| execute(suite, dir, &reference))
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("validation: {e}");
            ExitCode::FAILURE
        }
    }
}
