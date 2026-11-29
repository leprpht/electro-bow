use crate::{Result, ensure, evidence};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

#[derive(Deserialize, Serialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Status {
    Running,
    Failed,
    Interrupted,
    Passed,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    schema: u32,
    suite: String,
    run_id: String,
    status: Status,
    executable_sha256: String,
    revision: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    elapsed_seconds: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    artifacts: Option<BTreeMap<String, String>>,
}
fn files(dir: &Path) -> Result<BTreeMap<String, String>> {
    fn walk(root: &Path, dir: &Path, entries: &mut BTreeMap<String, String>) -> Result<()> {
        for file in fs::read_dir(dir)? {
            let f = file?;
            let path = f.path();
            if f.file_type()?.is_dir() {
                walk(root, &path, entries)?;
            } else if f.file_type()?.is_file() {
                let name = path
                    .strip_prefix(root)?
                    .to_str()
                    .ok_or("artifact path encoding")?
                    .replace('\\', "/");
                if name != "receipt.json" {
                    entries.insert(name, evidence::digest(&path)?);
                }
            } else {
                return Err(format!("unexpected artifact type {}", path.display()).into());
            }
        }
        Ok(())
    }
    let mut result = BTreeMap::new();
    walk(dir, dir, &mut result)?;
    Ok(result)
}
fn sha(text: &str, digits: usize) -> bool {
    text.len() == digits
        && text
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}
pub(crate) fn runtime_inputs() -> Result<BTreeMap<String, String>> {
    let output = crate::process::check(std::process::Command::new("git").args([
        "ls-files",
        "-z",
        "rust/dsp",
        "tools/validation",
        "Source",
        "CMakeLists.txt",
        "Cargo.toml",
        "Cargo.lock",
        "rust-toolchain.toml",
    ]))?;
    let mut inputs = BTreeMap::new();
    for raw in output.stdout.split(|v| *v == 0).filter(|s| !s.is_empty()) {
        let name = std::str::from_utf8(raw)?;
        inputs.insert(name.to_owned(), evidence::digest(Path::new(name))?);
    }
    ensure(!inputs.is_empty(), "empty runtime input inventory")?;
    Ok(inputs)
}

fn validate_environment(source: &Value, receipt: &Receipt) -> Result<()> {
    let rustc = source["rustc"].as_str().ok_or("missing rustc identity")?;
    let target = source["target"]
        .as_str()
        .ok_or("missing compilation target")?;
    let profile = source["profile"]
        .as_str()
        .ok_or("missing compilation profile")?;
    ensure(
        rustc
            .strip_prefix("rustc ")
            .is_some_and(|v| v.starts_with(|c: char| c.is_ascii_digit()))
            && target.split('-').count() >= 2
            && target.split('-').all(|s| {
                !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            })
            && matches!(profile, "debug" | "release"),
        "invalid Rust build identity",
    )?;
    if receipt.executable_sha256 == evidence::digest(&std::env::current_exe()?)? {
        ensure(
            rustc == env!("VALIDATION_RUSTC")
                && target == env!("VALIDATION_TARGET")
                && profile == env!("VALIDATION_PROFILE")
                && source["source_sha256"] == env!("VALIDATION_SOURCE_SHA256"),
            "provenance differs from inspecting executable",
        )?;
    }
    ensure(
        source["inputs"] == serde_json::to_value(runtime_inputs()?)?,
        "runtime input inventory or digest mismatch",
    )
}
fn timing_suite(suite: &str) -> bool {
    matches!(
        suite,
        "i1-production-probe" | "i1-production-timing" | "i1-production-stress"
    )
}
fn preserve_failed_measurements(suite: &str) -> bool {
    timing_suite(suite)
        || matches!(
            suite,
            "integrated-performance"
                | "integrated-stress"
                | "integrated-engine"
                | "integrated-acoustic"
                | "integrated-package"
        )
}
pub fn inspect(dir: &Path, suite: &str) -> Result<Value> {
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(dir.join("runner.lock"))?;
    let idle = match lock.try_lock() {
        Ok(()) => true,
        Err(fs::TryLockError::WouldBlock) => false,
        Err(fs::TryLockError::Error(e)) => return Err(e.into()),
    };
    let current = dir.join("current.json");
    let mut value = evidence::strict(&fs::read(&current)?)?;
    let r: Receipt = serde_json::from_value(value.clone())?;
    ensure(
        matches!(r.schema, 2 | 3)
            && r.suite == suite
            && r.run_id.starts_with("run-")
            && r.run_id[4..].len() == 6
            && r.run_id[4..].bytes().all(|v| v.is_ascii_alphanumeric())
            && sha(&r.executable_sha256, 64)
            && sha(&r.revision, 40),
        "invalid run identity",
    )?;
    ensure(
        idle || r.status == Status::Running,
        "publication in progress",
    )?;
    let run = dir.join(&r.run_id);
    if r.status == Status::Running && idle {
        value["status"] = "interrupted".into();
        evidence::atomic(&run.join("receipt.json"), &value)?;
        evidence::atomic(&current, &value)?;
    } else if r.status == Status::Passed
        || (r.status == Status::Failed
            && preserve_failed_measurements(suite)
            && r.artifacts.is_some())
    {
        ensure(
            (r.error.is_none() == (r.status == Status::Passed))
                && r.elapsed_seconds.is_some_and(|s| s.is_finite() && s >= 0.),
            "invalid successful receipt",
        )?;
        ensure(
            evidence::strict(&fs::read(run.join("receipt.json"))?)? == value,
            "published run receipt",
        )?;
        if r.schema == 2 {
            // Some schema 2 snapshots were produced by the prior executable on the transition commit.
            crate::process::check(std::process::Command::new("git").args([
                "merge-base",
                "--is-ancestor",
                &r.revision,
                "61227ae8b3b95662fbcabfd665fbd83731dbd105",
            ]))?;
        }
        let inventory = r.artifacts.as_ref().ok_or("missing artifact inventory")?;
        ensure(
            inventory.contains_key("evidence.json") && &files(&run)? == inventory,
            "published artifact inventory or digest mismatch",
        )?;
        ensure(
            r.schema < 3 || inventory.contains_key("provenance.json"),
            "missing source provenance",
        )?;
        if inventory.contains_key("provenance.json") {
            let source = evidence::strict(&fs::read(run.join("provenance.json"))?)?;
            validate_environment(&source, &r)?;
            ensure(
                source["run_id"] == r.run_id
                    && source["suite"] == suite
                    && source["executable_sha256"] == r.executable_sha256
                    && source["revision"] == r.revision
                    && source["source_sha256"].as_str().is_some_and(|s| sha(s, 64)),
                "source provenance disagrees with receipt",
            )?;
        }
        if timing_suite(suite) {
            let status = std::process::Command::new("git")
                .args([
                    "merge-base",
                    "--is-ancestor",
                    &r.revision,
                    "28b36303e2b75f8111dc3f0ed982138b8aa7e281",
                ])
                .status()?;
            ensure(
                matches!(status.code(), Some(0 | 1)),
                "timing revision ancestry",
            )?;
            let env = evidence::strict(&fs::read(run.join("timing-environment.json"))?)?;
            ensure(
                env.get("policy").is_some() == !status.success(),
                "timing policy generation",
            )?;
        }
        let graded = dependent(
            &fs::read(run.join("evidence.json"))?,
            suite,
            &r.run_id,
            &run,
        );
        if r.status == Status::Failed {
            let err = graded
                .err()
                .ok_or("failed timing disposition mismatch")?
                .to_string();
            ensure(r.error.as_deref() == Some(&err), "failed timing reason")?;
            return Ok(value);
        }
        let payload = graded?;
        if r.schema == 3 {
            crate::qualification::validate_children(
                &run,
                suite,
                &payload["results"],
                &r.revision,
                &r.executable_sha256,
            )?;
        }
    }
    Ok(value)
}

pub(crate) fn dependent(bytes: &[u8], suite: &str, id: &str, run: &Path) -> Result<Value> {
    let payload = evidence::strict(bytes)?;
    ensure(
        payload["run_id"] == id
            && payload["suite"] == suite
            && payload
                .get("results")
                .is_some_and(|v| v.is_object() || v.is_array()),
        "dependent evidence run/suite/schema",
    )?;
    if suite == "i1-layout" {
        ensure(
            payload["results"] == crate::identity::layout::run()?,
            "dependent layout field contract",
        )?;
    }
    if suite == "i1-contract" {
        crate::identity::stereo::validate_contract(&payload["results"], run)?;
    }
    crate::identity::production::validate(suite, &payload["results"], run)?;
    Ok(payload)
}

pub fn run(suite: &str, root: &Path, body: impl FnOnce(&Path) -> Result<Value>) -> Result<()> {
    let dir = root.join(suite);
    fs::create_dir_all(&dir)?;
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("runner.lock"))?;
    lock.try_lock()?;
    let current = dir.join("current.json");
    // Retire the public pointer before any subsequent setup step can fail.
    match fs::remove_file(&current) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    let path = tempfile::Builder::new()
        .prefix("run-")
        .tempdir_in(&dir)?
        .keep();
    let id = path.file_name().unwrap().to_str().ok_or("run name")?;
    let revision =
        crate::process::check(std::process::Command::new("git").args(["rev-parse", "HEAD"]))?;
    let mut receipt = Receipt {
        schema: 3,
        suite: suite.into(),
        run_id: id.into(),
        status: Status::Running,
        executable_sha256: evidence::digest(&std::env::current_exe()?)?,
        revision: String::from_utf8(revision.stdout)?.trim().into(),
        elapsed_seconds: None,
        error: None,
        artifacts: None,
    };
    evidence::atomic(&current, &serde_json::to_value(&receipt)?)?;
    let start = Instant::now();
    let result = (|| -> Result<Value>{
        let compiled=env!("VALIDATION_SOURCE_SHA256");
        ensure(crate::source_identity::calculate(Path::new("tools/validation-rs"))?==compiled,"validation executable built from different sources")?;
        let inputs = runtime_inputs()?;
        evidence::atomic(&path.join("provenance.json"),&json!({"source_sha256":compiled,"revision":receipt.revision,"executable_sha256":receipt.executable_sha256,"run_id":id,"suite":suite,"rustc":env!("VALIDATION_RUSTC"),"target":env!("VALIDATION_TARGET"),"profile":env!("VALIDATION_PROFILE"),"inputs":inputs}))?;
        body(&path)
    })().and_then(|v| {
        let grade = crate::identity::production::validate(suite,&v,&path);
        if preserve_failed_measurements(suite) {
            evidence::atomic(&path.join("evidence.json"), &json!({"suite":suite,"run_id":id,"results":v}))?;
            receipt.artifacts = Some(files(&path)?);
            return grade;
        }
        grade?;
        crate::qualification::validate_children(&path, suite, &v, &receipt.revision, &receipt.executable_sha256)?;
        evidence::atomic(
            &path.join("evidence.json"),
            &json!({"suite":suite,"run_id":id,"results":v}),
        )?;
        receipt.artifacts = Some(files(&path)?);
        Ok(())
    });
    receipt.elapsed_seconds = Some(start.elapsed().as_secs_f64());
    receipt.status = if result.is_ok() {
        Status::Passed
    } else {
        Status::Failed
    };
    if let Err(e) = &result {
        receipt.error = Some(e.to_string());
    }
    let value = serde_json::to_value(receipt)?;
    evidence::atomic(&path.join("receipt.json"), &value)?;
    evidence::atomic(&current, &value)?;
    println!(
        "{suite} {} {}",
        value["status"].as_str().unwrap(),
        path.display()
    );
    result
}
pub fn current_artifact(root: &Path, suite: &str, name: &str) -> Result<PathBuf> {
    let dir = root.join(suite);
    let receipt = inspect(&dir, suite)?;
    ensure(
        receipt["status"] == "passed" && receipt["artifacts"].get(name).is_some(),
        "required successful artifact missing",
    )?;
    Ok(dir
        .join(receipt["run_id"].as_str().ok_or("run id")?)
        .join(name))
}
