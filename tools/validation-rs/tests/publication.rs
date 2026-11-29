// Exercise the public entry point so a stale passing invocation cannot hide a failure.
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}
fn cmd(out: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_electrobow-validation"));
    cmd.current_dir(root())
        .args(args)
        .env("ELECTROBOW_VALIDATION_OUT", out);
    cmd
}
fn current(out: &Path, suite: &str) -> Value {
    serde_json::from_slice(&fs::read(out.join(suite).join("current.json")).unwrap()).unwrap()
}
#[test]
fn a_new_failure_supersedes_success_and_dependent_readers_reject_damage() {
    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path();
    assert!(cmd(out, &["fixtures"]).output().unwrap().status.success());
    assert!(
        cmd(out, &["inspect", "fixtures"])
            .output()
            .unwrap()
            .status
            .success()
    );
    let before = current(out, "fixtures");
    let dir = out
        .join("fixtures")
        .join(before["run_id"].as_str().unwrap());
    let evidence = dir.join("evidence.json");
    let saved = fs::read(&evidence).unwrap();
    for invalid in [br#"{"nested":{"v":0,"v":1}}"#.as_slice(), b"[1e999]", b"{}"] {
        fs::write(&evidence, invalid).unwrap();
        assert!(
            !cmd(out, &["artifact", "fixtures", "evidence.json"])
                .output()
                .unwrap()
                .status
                .success()
        );
    }
    fs::write(&evidence, saved).unwrap();
    assert!(
        cmd(out, &["artifact", "fixtures", "evidence.json"])
            .output()
            .unwrap()
            .status
            .success()
    );
    let bad_working_dir = root().join("tools/validation-rs");
    assert!(
        !cmd(out, &["fixtures"])
            .current_dir(bad_working_dir)
            .output()
            .unwrap()
            .status
            .success()
    );
    let failed = current(out, "fixtures");
    assert_eq!(failed["status"], "failed");
    assert_ne!(failed["run_id"], before["run_id"]);
    assert!(
        !cmd(out, &["inspect", "fixtures"])
            .output()
            .unwrap()
            .status
            .success()
    );
}
#[test]
fn interrupted_writer_and_concurrent_attempt() {
    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path();
    let suite = "o1-replay";
    let mut writer = cmd(out, &[suite])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let started = Instant::now();
    while !out.join(suite).join("current.json").exists() {
        assert!(
            started.elapsed() < Duration::from_secs(30) && writer.try_wait().unwrap().is_none()
        );
        thread::sleep(Duration::from_millis(5));
    }
    let running = current(out, suite);
    assert_eq!(running["status"], "running");
    assert!(!cmd(out, &[suite]).output().unwrap().status.success());
    assert_eq!(current(out, suite), running);
    writer.kill().unwrap();
    writer.wait().unwrap();
    assert!(
        !cmd(out, &["inspect", suite])
            .output()
            .unwrap()
            .status
            .success()
    );
    let interrupted = current(out, suite);
    assert_eq!(interrupted["run_id"], running["run_id"]);
    assert_eq!(interrupted["status"], "interrupted");
    let terminal = out
        .join(suite)
        .join(running["run_id"].as_str().unwrap())
        .join("receipt.json");
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(terminal).unwrap()).unwrap(),
        interrupted
    );
}

#[test]
fn inspect_rejects_coherently_rehashed_incomplete_provenance() {
    use sha2::{Digest, Sha256};
    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path();
    assert!(cmd(out, &["fixtures"]).output().unwrap().status.success());
    let original = current(out, "fixtures");
    let copy = out.join("copy");
    let suite = copy.join("fixtures");
    let id = original["run_id"].as_str().unwrap();
    let run = suite.join(id);
    fs::create_dir_all(&run).unwrap();
    fs::copy(out.join("fixtures/runner.lock"), suite.join("runner.lock")).unwrap();
    for file in fs::read_dir(out.join("fixtures").join(id)).unwrap() {
        let file = file.unwrap();
        fs::copy(file.path(), run.join(file.file_name())).unwrap();
    }
    let path = run.join("provenance.json");
    let valid: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    for missing in [
        &["inputs", "rustc", "target", "profile"][..],
        &["inputs"],
        &["rustc"],
        &["target"],
        &["profile"],
    ] {
        let mut source = valid.clone();
        for key in missing {
            source.as_object_mut().unwrap().remove(*key);
        }
        let bytes = serde_json::to_vec(&source).unwrap();
        let mut receipt = original.clone();
        receipt["artifacts"]["provenance.json"] = format!("{:x}", Sha256::digest(&bytes)).into();
        fs::write(&path, bytes).unwrap();
        let receipt = serde_json::to_vec(&receipt).unwrap();
        fs::write(run.join("receipt.json"), &receipt).unwrap();
        fs::write(suite.join("current.json"), receipt).unwrap();
        let result = cmd(&copy, &["inspect", "fixtures"]).output().unwrap();
        assert!(!result.status.success());
        let reason = String::from_utf8(result.stderr).unwrap();
        assert!(
            reason.contains("rustc identity")
                || reason.contains("compilation")
                || reason.contains("runtime input inventory"),
            "{reason}"
        );
    }
}

#[test]
fn dependent_layout_is_strict_after_coherent_rehash() {
    use sha2::{Digest, Sha256};

    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path();
    let suite = "i1-layout";
    assert!(cmd(out, &[suite]).output().unwrap().status.success());
    let receipt = current(out, suite);
    let run = out.join(suite).join(receipt["run_id"].as_str().unwrap());
    let report = run.join("evidence.json");
    let original = fs::read_to_string(&report).unwrap();
    let mut wrong_type: Value = serde_json::from_str(&original).unwrap();
    assert!(wrong_type["results"]["measured_allocations"].is_null());
    wrong_type["results"]["maximum"]["analysis_bytes"] = "61376".into();
    let mut inputs = vec![serde_json::to_string(&wrong_type).unwrap()];
    for value in ["NaN", "Infinity", "-Infinity", "1e999", "?"] {
        inputs.push(original.replacen(
            "\"results\": {",
            &format!("\"results\": {{\"extension\":{value},"),
            1,
        ));
    }
    inputs.push(original.replacen("\"results\": {", "\"results\": {}, \"results\": {", 1));
    for bytes in inputs {
        assert_ne!(bytes, original);
        let mut coherent = receipt.clone();
        coherent["artifacts"]["evidence.json"] = format!("{:x}", Sha256::digest(&bytes)).into();
        fs::write(&report, bytes).unwrap();
        let receipt_bytes = serde_json::to_vec(&coherent).unwrap();
        fs::write(run.join("receipt.json"), &receipt_bytes).unwrap();
        fs::write(out.join(suite).join("current.json"), receipt_bytes).unwrap();
        let result = cmd(out, &["artifact", suite, "evidence.json"])
            .output()
            .unwrap();
        assert!(!result.status.success());
        let reason = String::from_utf8(result.stderr).unwrap();
        assert!(!reason.contains("digest mismatch"), "{reason}");
    }
}

#[test]
fn corrected_contract_requires_graded_results_and_run_local_traces() {
    use serde_json::json;
    use sha2::{Digest, Sha256};
    let tmp = tempfile::tempdir().unwrap();
    let suite = "i1-contract";
    let original = tmp.path().join("original");
    let copy = tmp.path().join("copy");
    let published = cmd(&original, &[suite]).output().unwrap();
    assert!(
        published.status.success(),
        "{}",
        String::from_utf8_lossy(&published.stderr)
    );
    let receipt = current(&original, suite);
    let id = receipt["run_id"].as_str().unwrap();
    let run = copy.join(suite).join(id);
    fs::create_dir_all(&run).unwrap();
    fs::File::create(copy.join(suite).join("runner.lock")).unwrap();
    for entry in fs::read_dir(original.join(suite).join(id)).unwrap() {
        let file = entry.unwrap();
        fs::copy(file.path(), run.join(file.file_name())).unwrap();
    }
    let report = "evidence.json";
    let valid = fs::read(run.join(report)).unwrap();
    let parsed: Value = serde_json::from_slice(&valid).unwrap();
    let layout = &parsed["results"]["layout"];
    assert_eq!(layout.get("measured_stack"), Some(&Value::Null));
    assert_eq!(layout.get("allocator_overhead"), Some(&Value::Null));

    let publish = |file: &str, bytes: &[u8]| {
        let mut coherent = receipt.clone();
        coherent["artifacts"][file] = format!("{:x}", Sha256::digest(bytes)).into();
        fs::write(run.join(file), bytes).unwrap();
        let bytes = serde_json::to_vec(&coherent).unwrap();
        fs::write(run.join("receipt.json"), &bytes).unwrap();
        fs::write(copy.join(suite).join("current.json"), bytes).unwrap();
    };
    let inspect = ["inspect", suite];
    let rejects = |args: &[&str], reason: &str| {
        let result = cmd(&copy, args).output().unwrap();
        assert_eq!(result.status.code(), Some(1));
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(reason),
            "{args:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
    };

    publish(report, &valid);
    assert!(cmd(&copy, &inspect).output().unwrap().status.success());
    for (name, replacement, predicate) in [
        ("joined", Some(Value::Null), "required"),
        ("arithmetic", None, "required"),
        ("withdrawal", Some(json!({})), "required"),
        ("packed", Some(json!([])), "required"),
        ("layout", Some(json!({})), "required"),
        ("joined", Some(json!({"cases":[]})), "graded"),
    ] {
        let mut probe = parsed.clone();
        let results = probe["results"].as_object_mut().unwrap();
        if let Some(value) = replacement {
            results.insert(name.into(), value);
        } else {
            results.remove(name);
        }
        publish(report, &serde_json::to_vec(&probe).unwrap());
        let reason = format!("{predicate} i1-contract section {name}");
        rejects(&inspect, &reason);
        if probe["results"]["joined"].is_null() {
            rejects(&["i1-evidence"], &reason);
        }
    }

    publish(report, &valid);
    let file = "ordinary.f64le";
    let mut trace = fs::read(run.join(file)).unwrap();
    trace[0] ^= 1;
    publish(file, &trace);
    rejects(&inspect, "graded i1-contract trace ordinary.f64le");
}

/// Run with ELECTROBOW_A2_POSITIVE pointing at the passing qualification root.
#[test]
#[ignore = "requires a matching completed pitch-final qualification"]
fn final_a2_review_10_rehashed_receipts() {
    use sha2::{Digest, Sha256};
    let source = PathBuf::from(std::env::var_os("ELECTROBOW_A2_POSITIVE").unwrap());
    let suite = "pitch-final";
    assert!(
        cmd(&source, &["inspect", suite])
            .status()
            .unwrap()
            .success()
    );
    let original = current(&source, suite);
    let id = original["run_id"].as_str().unwrap();
    for (file, reason) in [
        ("rows.jsonl", "registered pitch lattice"),
        ("timings.json", "registered resource measurements"),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let dest = tmp.path().join(suite);
        let run = dest.join(id);
        fs::create_dir_all(&run).unwrap();
        fs::copy(
            source.join(suite).join("runner.lock"),
            dest.join("runner.lock"),
        )
        .unwrap();
        for entry in fs::read_dir(source.join(suite).join(id)).unwrap() {
            let entry = entry.unwrap();
            fs::copy(entry.path(), run.join(entry.file_name())).unwrap();
        }
        let data = fs::read(run.join(file)).unwrap();
        let bytes = if file == "rows.jsonl" {
            let split = data.iter().position(|b| *b == b'\n').unwrap();
            let mut row: Value = serde_json::from_slice(&data[..split]).unwrap();
            row["decimation"] = 0.into();
            row["H"] = 0.into();
            row["first_ms"] = Value::Null;
            let mut bytes = serde_json::to_vec(&row).unwrap();
            bytes.extend_from_slice(&data[split..]);
            bytes
        } else {
            let mut rows: Value = serde_json::from_slice(&data).unwrap();
            let row = rows[0].as_object_mut().unwrap();
            row.remove("worker_stack_bytes").unwrap();
            row.remove("blocks").unwrap();
            serde_json::to_vec(&rows).unwrap()
        };
        let mut receipt = original.clone();
        receipt["artifacts"][file] = format!("{:x}", Sha256::digest(&bytes)).into();
        fs::write(run.join(file), bytes).unwrap();
        let receipt = serde_json::to_vec(&receipt).unwrap();
        fs::write(run.join("receipt.json"), &receipt).unwrap();
        fs::write(dest.join("current.json"), receipt).unwrap();
        let result = cmd(tmp.path(), &["inspect", suite]).output().unwrap();
        assert!(!result.status.success());
        let error = String::from_utf8(result.stderr).unwrap();
        assert!(error.contains(reason), "{error}");
    }
}
