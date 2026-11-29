# Rust validation guide

## Reproducing the local 1.7.0 evidence

Run `pitch-final`, `integrated-engine`, `integrated-acoustic`, `integrated-audition`, `integrated-package`, `integrated-performance` and `integrated-stress` individually with the Release validator. Use the same executable for `inspect SUITE`. Set `ELECTROBOW_VALIDATION_OUT` to a separate evidence root. The audition and package suites use the extracted universal bundle at `build/1.7.0/extracted/ElectroBow.vst3` and the native Release validation host. Timing uses the staged universal image with the same SHA-256. Audition and fallback comparison also require the saved 1.6.0 comparison bundle and the licensed fixture corpus. The timing suites are intended to run alone. Seven practical cells run at least one elapsed minute each, and mixed stress takes ten elapsed minutes. The reader reconstructs distributions and miss classifications from the retained cells. A failed timing receipt retains the measurements. After all nine qualified children exist at a common product and runner revision, run `inspect-candidate` on that evidence root. It rechecks the public receipts, image digests, stereo delivery and audition protection. It prints the aggregate and exits nonzero when a measured gate failed. [Revisions, paths and results](status/ELECTROBOW_1_7_0_RELEASE_READINESS.md)

Run from the ElectroBow repository root. Install the toolchain in `rust-toolchain.toml`. The non-shipping workspace has its own lockfile. A fresh machine needs one dependency fetch.

```sh
export PATH="$HOME/.cargo/bin:$PATH"
manifest=tools/validation-rs/Cargo.toml
cargo fetch --locked --manifest-path "$manifest"
cargo build --release --locked --offline --manifest-path "$manifest"
v=tools/validation-rs/target/release/electrobow-validation
"$v" list
"$v" fixtures
"$v" contact
"$v" inspect contact
```

On Windows use the corresponding `.exe`. Native packaging needs a configured Release CMake tree and JUCE. Set `JUCE_PATH` when JUCE is outside the default `JUCE` directory. Historical O1 state comparison needs Git history including `0c98f608`. The C++ offline epoch comparison needs a C++17 compiler available as `clang++`. Platform availability is recorded in the [stage handoff](status/STAGE_V1_RUST_VALIDATION_MIGRATION.md).

The standalone Rust workspace is ElectroBow’s authoritative validation infrastructure and the default for permanent validation. Use Cargo and direct CMake for local development without Python. Review 8.2 governs DSP qualification and implementation authority. [Direct CMake build](../../README.md#build) · [Cutover decision](status/REVIEW_V1_1_RUST_VALIDATION_CLOSURE.md) · [Review 8.2 authorization](status/REVIEW_08_2_I1_STREAMING_QUALIFICATION.md#final-authorization)

## Qualification commands

Run the electrical exit and the full frozen comparison from the repository root with the release executable above and the configured native build. The complete command consumes the existing frozen reference directory.

```sh
"$v" o2-qualification
"$v" inspect o2-qualification
"$v" qualification build/validation-migration/reference
"$v" inspect qualification
```

Use `"$v" regression` for the fresh regression producers when the historical comparison data is unavailable. The full qualification also requires the frozen comparisons and canonical artifact gate. Review `comparisons.json` for the completed comparison inventory and unresolved artifact differences. The equivalence matrix maps the Rust suites to the existing stage criteria. [Frozen reference preparation](#frozen-comparison-and-review) · [Equivalence matrix](VALIDATION_RUST_EQUIVALENCE_MATRIX.md)

## Workspace ownership

| Location under tools/validation-rs | Responsibility |
|---|---|
| src/main.rs, publication.rs, evidence.rs | CLI, exclusive invocation, atomic receipts, strict JSON and SHA-256 |
| src/contact/ | Exact rational interpolation, input schedules, physical grading and branch mutants |
| src/ring.rs | Chronological seed, wrap, arrivals and absolute loop-delay oracle |
| src/replay.rs, process.rs | Build disposable actual-code adapters from private sources and run native tools |
| src/observation.rs | Current-period absolute-time two-ray reference and original M5 WAV encoding |
| src/electrical/ | Pole convolution, warped analytical transfer, all-rate electrical measurements, committed carrier taps, timing and compiled electrical defects |
| src/identity/ and src/identity.rs | Independent correction bank, complete-window QR, historical offline epoch ABI, moving and stationary grading |
| src/pitch/ | Causal HP/FIR, direct-window differences, acquisition, lag and confidence diagnostics |
| src/audio.rs, numerics.rs | Canonical container and decoded identities, windows, FFT and direct complex projections |
| src/mutations.rs, contracts/ | Source edits, nominated first failures, historical state replay and fixture definitions |
| reference/ | Entry-stack fixture extraction and compact canonical hashes. These programs execute only for historical comparisons. |

The root production workspace and both CMake Cargo invocations continue to use the root lockfile. Production code has no dependency on the validation workspace. Processes running the existing Rust adapters own actual measurements. Oracle modules own expected values. The retained C++ epoch supplies the historical candidate. Stage 08.3 runs a separate corrected Rust epoch and emitted-output transaction. The full-window QR uses rectangular input samples. The independent Rust bank retains complex state separate from the epoch. The stationary grader receives the original converted M5 directly from the verified 30-column carrier. Four returned electrical paths enter the epoch, including the separately executed automated/factory path.

## Reproduction and results

| Operation | Rust subcommand |
|---|---|
| Canonical WAV bytes, metadata, normalized decoded samples | `fixtures` |
| Stored-graph vs actual solver, chronological ring | `contact`, `ring` |
| Rebuild named defective contact, ring, guide and O1 variants | `contact-mutants`, `mutations` |
| Captured physical/O1 parity, eager observed rays, canonical engineering M5 WAVs | `o1-replay` |
| Bitwise historical observed/unobserved private state | `o1-state` |
| O2 producer traces, original M5, returned taps, engineering WAVs | `o2-carrier` |
| Transfer, impulse and step, convolution and lifecycle | `o2-bench` |
| Actual callback workload receipts, exact terminal identity | `o2-timing` |
| Defective electrical lanes and harnesses | `o2-mutants` |
| Causal pitch, confidence and expected octave errors | `pitch` |
| Offline 108 stationary depths and nine unsafe cases | `i1-stationary` |
| Seven-rate motion and fourth-path delivery | `i1-motion` |
| Packed fields, 13 fitted vectors and every scheduled trial vs QR | `i1-qr` |
| Standalone bank, 17 little-endian f64 words in and six out per tick | `i1-bank-stream <rate>` |
| Native build, CTest and macOS signature, VST3 factory and 19 ABI exports | `native` |
| Run contact/ring/utility differential against historical sample words | `compare [reference-dir]` |
| All pitch rows or the original C++ four-path outputs | `pitch-compare [reference-dir]`, `i1-bank-compare [reference-dir]` |
| Physical scoring and original SciPy instantaneous pitch comparison | `guide`, `guide-compare [reference-dir]` |
| O2 acoustic windows, corners, matched WAV and listening ZIP, measured chirp and provenance negatives | `o2-acoustic`, `o2-acoustic-compare [reference-dir]`, `o2-sweep`, `o2-records` |
| Stationary source publications, independent moving decisions and source mutants | `i1-capture`, `i1-motion`, `i1-path-mutants` |
| Corrected stereo emitted A4, signed fade, permission deadlines, packed QR, fault probes and exact proposed layout | `i1-contract` |
| Submitted and disputed prepared capacity, retained deadline and phase faults, surviving producer comparison | `i1-layout`, `i1-review82`, `signed-compare [reference-dir]` |
| Controlled source inventory, preregistered calibration and withheld scoring | `recordings <manifest>`, `repeatability <manifest>`, `recording-controls` |
| Actual late guide launch and all retained O1 descriptive measurements | `guide-negative`, `o1-compare [reference-dir]` after `o1-replay` |
| Full fresh O2 group and all 54 named negative controls | `o2-qualification` |
| Historical electrical measurements, lifecycle and timing batch/terminal differential | `o2-electrical-compare [reference-dir]` after the seven O2 producers |
| Original acquisition clocks, publication vectors, collisions and expiry boundaries | `i1-clock`, `i1-clock-compare [reference-dir]`, `i1-events` |
| Stationary sweeps and field-by-field comparison to the historical 36-case report | `i1-stationary-compare [reference-dir]` after `i1-stationary` |
| Compile defective transactions and regrade altered reports and actual waveform data | `i1-transaction-mutants`, `i1-evidence` after its fifteen child measurements |
| Two independent lanes, signed delivery and M6 fault retirement | `i1-stereo` |
| Six recorded G3 sources, fifteen pair contrasts, matched historical archive | `i1-sources`, then `i1-listening` with the current `i1-motion` clips |
| Reconstruct Stage 04 M5, S5 and pickup observations and all nine WAVs | `research-observation`, `research-observation-compare [reference-dir]` |
| Historical Stage 08 fixed-bin grid, dynamics, real captures, listening archive and independent negative study | `i1-study`, `i1-study-controls`, `i1-study-compare [reference-dir]` |
| Verify all historical motion report cells, per-rate moving delivery and uneven 47,001 Hz execution | `i1-motion-compare [reference-dir]`, `i1-joined-motion`, `i1-uneven` |
| Arithmetic fault injection, trial and epoch retirement and registered stream differential | `i1-faults`, `i1-retirement`, `i1-stream-compare [reference-dir]` |
| Check original false moving witnesses, signed zeros, recovery and the complete 105-file inventory | `i1-integrity`, `i1-artifacts` |
| Headless packaged VST3 with original dry/wet case inventory | `package` |
| Fresh nested suites, fresh suites plus historical comparisons, complete qualification gate | `regression`, `differential [reference-dir]`, `qualification` |
| Read the current invocation and check its artifact inventory | `inspect <suite>`, `artifact <suite> <relative-file>` |

Set `ELECTROBOW_VALIDATION_OUT` to use a different output directory. Default output is under `build/validation-migration/rust/<suite>/`. Each invocation has a unique directory. `current.json` identifies the current run, and `receipt.json` identifies its terminal status. Schema 3 binds run ID, source revision, executable digest, built validation source/contract digest, compiler/target/profile, runtime input inventory and artifacts. For schema 3, inspect from a checkout with the recorded runtime inputs. The reader compares the complete input inventory and digests, checks the compiler, target and profile, and binds the build fields when inspecting with the producing executable. Aggregate inspection reopens its run-local child receipts. The reader accepts historical schema 2 snapshots through the schema transition revision. A successful run returns 0. A failed check, missing dependency, concurrent writer or malformed input exits nonzero. Inspection reconciles abandoned running receipts with the runner lock. JSON ingestion rejects nested duplicate keys, nonfinite values and overflowing literals. Optional measurements use JSON null.

Keep expected outcomes on the frozen side of a comparison. Record windows, units, signed-zero policy, FFT scaling, execution identity and eligibility rules with every fixture. Preserve actual counterexamples as executable source mutations. A failed compiler or missing input never earns a behavioral rejection. Permanent licensed audio stays at its attributed path. Generated reports, executables and audio belong under ignored build directories.


## Frozen comparison and review

The existing Python validation and independent offline C++ sources are retained in place at the frozen comparison revision `fcc272f8ec7a0472917c1e787edbd2918dcc3ae0`. They preserve earlier study results and support historical differential checks. Future changes to Rust validation require no parallel update of the frozen implementations. For historical comparison the Rust CLI compiles the retained C++ epoch and uses independent Rust mathematics for the expected results.

The default comparison directory is `build/validation-migration/reference`. On arm64 macOS install the six pinned packages in the Python 3.9.6 environment named by `ELECTROBOW_REFERENCE_PYTHON`, build the original Release package, then run `sh tools/validation-rs/reference/reproduce.sh` from the project root. This checks out the entry revision, runs the historical suites, exercises the surviving half-product variant and exports comparison data. Freeze scripts are reference-side extraction tools. Run `"$v" differential` to execute both new producers and comparisons. The nested invocation uses a single copied executable throughout and writes one child inventory per aggregate. `qualification` checks the fresh artifact audit and returns nonzero for an unresolved canonical difference. Its invocation keeps `inventory.json`, `electrical.json`, the child receipts and, on an unresolved difference, `unqualified.json`. The complete half-product and carrier mutation controls require the named subordinate predicate to be the first failing boundary. [Historical environment](../../tools/validation-rs/reference/requirements-macos-arm64.txt) · [Disposition and open owners](status/STAGE_V1_RUST_VALIDATION_MIGRATION.md)

The Build and test workflow compiles and exercises the validation workspace on each platform. A manual workflow dispatch also runs the full Rust regression on macOS with Git history for O1 private-state replay. Its artifact contains the aggregate receipt, child inventory and failure logs. A local `differential` additionally requires the original frozen run. Hosted execution of the new workflow is pending.

On macOS, after `"$v" package`, run the recorded guitar regression with `cargo test --release --locked --offline --manifest-path tools/validation-rs/Cargo.toml --test packaged_recordings -- --ignored --nocapture`. It renders four fixed guitar inputs through the current VST3, verifies the dry PCM24 hashes and checks bounded wet output, exact same-block recall and recall within `1e-6` FS across block sizes. It prints the directory containing the WAVs and comparison receipt.

For bitwise replay of the frozen 1.6.0 audio, set `ELECTROBOW_LEGACY_VST3` to the absolute path of the historical VST3. Run `"$v" package-legacy` and the same recorded guitar command with that variable set to check the historical payloads. The `electrobow-1.6.0-v5.state` fixture was captured through the JUCE validation host from the 1.6.0 VST3 using Attack 50, Bow Character 1 and 0.5 for the other four controls. The current package check loads that state with all host controls initially zero and compares the audio with a render made using the saved settings.

## Stage 08.3 qualification

Use a fresh output root and the existing frozen reference. The aggregate also runs the corrected stationary and seven-rate motion gates and rebuilds the defective implementations. Keep the terminal receipts and comparison inventory for independent review.

```sh
export ELECTROBOW_VALIDATION_OUT=build/stage-08-3/final
"$v" i1-contract
"$v" o2-qualification
"$v" regression
"$v" qualification build/validation-migration/reference
"$v" inspect qualification
```

The corrected transaction and historical C++ ABI adapter share the same frame interface. The actual emitter returns the binary64 pre-link sample, checked binary32 output and cache. Its grader drives the separate Rust bank and rectangular QR from carrier and acquisition schedules. The per-case files are little-endian binary64 rows in host-tick, left/right order. The receipt names the columns, including the exact widening of each converted f32. The packed fit and original V17 denominator retain their existing bounds. [Corrected candidate](../../tools/validation-rs/src/identity/candidate.rs) · [Emission grader](../../tools/validation-rs/src/identity/stereo/closure.rs) · [Field layout](../../tools/validation-rs/src/identity/layout/prepared.rs)

## Stage 08.4 focused qualification

Use the release executable from the current validation workspace. From the repository root, verify that `build/CMakeCache.txt` names this checkout and that `build/validation-migration/native-host/CMakeCache.txt` names this checkout's `tools/validation-rs/native` source and its actual build directory. Configure the native host for Release with the checkout's JUCE. On the macOS review host, run under the existing Python-denying process profile.

```sh
export ELECTROBOW_VALIDATION_OUT=build/stage-08-4/final
v=tools/validation-rs/target/release/electrobow-validation
profile=build/review-v1/no-python.sb
sandbox-exec -f "$profile" "$v" qualification build/validation-migration/reference
sandbox-exec -f "$profile" "$v" inspect qualification
```

The complete invocation includes the corrected contract, layout, clock/event, evidence, native and historical suites. The Rust publication integration test exercises both CLI boundaries on the coherently rehashed null report. Run it with `cargo test --release --locked --offline --manifest-path tools/validation-rs/Cargo.toml --test publication`.

Inspection of corrected contract evidence uses the registered fixtures, independent bank/QR and emission graders, arithmetic probes and field-map builder. It needs the local Rust toolchain on PATH and temporary space for five stereo traces. Each process reuses its graded reference across reads, then checks the supplied five sections and the trace bytes in the inspected run. Schema 3 continues to bind the receipt, provenance, source inputs, child ownership and artifact inventory. [Required result inventory](I1_ACCEPTANCE_MATRIX.md#stage-084-prepared-storage-and-dependent-results) · [Stage handoff](status/STAGE_08_4_I1_FINAL_CLOSURE.md)

## Stage 09 isolated production I1

The following entry runs the actual Rust I1 module using injected controls. Run it from the repository root with the configured native host and Release plugin. The parent retains each child's receipt and completes the independent measurements even when a numerical gate fails. Its `qualification` child runs the complete frozen differential once. Timing uses seven concurrent rate workers. Each of the 420 rate/block/activity cells runs for at least 60 seconds of wall time, followed by a separate ten-minute stress run.

```sh
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"
export ELECTROBOW_VALIDATION_OUT=build/stage-09/final
cargo build --release --manifest-path tools/validation-rs/Cargo.toml --locked --offline
v=tools/validation-rs/target/release/electrobow-validation
sandbox-exec -f build/review-v1/no-python.sb "$v" i1-production-qualification build/validation-migration/reference
sandbox-exec -f build/review-v1/no-python.sb "$v" inspect i1-production-qualification
```

Focused entries use the `i1-production-` prefix followed by `numerics`, `controls`, `mutants`, `memory`, `audio`, `denormal`, `timing` or `stress`. Look for `components.json` and `joined.json` inside a failed numerical run. The latter identifies the first differing capture target, wet sample, product and mix. Timing miss files consist of pairs of little-endian u64 values giving the first host tick of the callback and measured nanoseconds. Quantiles use the reported bin width. The parent inventory records run-local status for each child. [Stage 09 submission](status/STAGE_09_ISOLATED_RUST_I1_IMPLEMENTATION.md)

### Stage 09.1 replay and timing evidence

Use the same Release build, verified native cache and Python-denying profile as Stage 09. Set `ELECTROBOW_VALIDATION_OUT=build/stage-09-1/final`. The production aggregate runs the frozen child once. It runs numerical, lifecycle, memory, denormal, audio and compiled controls before the short `i1-production-probe`. A failing probe leaves both long workloads deferred in the parent inventory. Standalone `i1-production-timing` and `i1-production-stress` remain the full-duration entries.

One interactive-QoS worker measures one configuration at a time. On Darwin the processing bracket uses CLOCK_UPTIME_RAW. CPU-clock and logical-core reads enclose the bracket. The histogram maps exact integer nanoseconds to callback counts. For percentile p take the smallest duration whose cumulative count reaches ceil(p×callbacks). Sum duration×count to reconstruct total measured time and mean CPU. `outside_ns` accounts for input generation, measurements and other elapsed time outside processing. Compare those measurements with the recorded empty and instrumented bracket medians.

Read the rate/block/activity miss files beside the row artifact. Each holds the absolute stereo host tick, wall-clock start and duration, enclosing thread-clock observations, sampled CPU IDs and actual event context from a separate deterministic replay. Lane masks use bit zero for left and bit one for right. The closure/trial and closure/A2 flags refer to same-tick events. The collision fixture alternates synchronized and staggered launches. A wall miss with a valid enclosing thread delta plus 2 µs strictly below the deadline can be attributed to time off thread with a reported clock resolution of at most 1 µs. Every other miss remains unresolved. Core samples alone cannot establish continuous residency.

Stress rotates 64, 127, 17, 1 and 8193 frames. The five distributions share one measurement interval. Reinspection checks the actual alternating fault and physical totals against the absolute event schedule. The `i1-production-controls` entry runs coherent timing substitutions through the dependent receipt reader. For audio, compare every newly rendered member against the pinned Stage 09 member digests. Identical renders reuse the historical archive identity.

### Stage 09.2 timing context and bounded FIR checks

Run the Stage 09.1 Release commands with a fresh output root, e.g. `build/stage-09-2/final`. Use the parent's run-local `children` directory as `ELECTROBOW_VALIDATION_OUT` for `inspect qualification` and the passed production suites. A failed parent returns a nonzero inspection status. Run `cargo test --release --locked --offline --features i1-replay instrument::i1 -- --nocapture` under the same Python-denying profile for emission words, independent lane invalidation and lag-state words.

The shared timing reader checks the lane-mask domain and replays each admissible miss from the workload's absolute sample schedule. Stress merges the validated mixed-block records by tick before replaying once. It checks each row's reset-relative events, host tick position and range against the five-block cycle. For passive tails it observes each monitor's trial cursor before the tick and closure after the tick. For active transactions it observes the accepted live owner, fault retirement, closure and trial. The control suite includes the Review 9.1 B=1 miss at tick 208. Its valid context has all masks and event flags clear. The public reinspection procedure and measured trace clocks are recorded in the submission. [Stage 09.2 evidence](status/STAGE_09_2_I1_REALTIME_CLOSURE.md)

## Stage 09.3 production qualification

Use the selected Release runner under the Python-denying profile and a fresh output root for the production parent. Run the frozen child once. Inspect children via the parent’s run-local children directory. The policy identifier I1-09.3-actual-host-B16 in timing-environment.json and each row’s validated scope distinguish the new inventory. A measured mandatory failure retains failed status and a digest inventory. Reinspection reconstructs distributions, context, collision absolute ticks and the terminal reason. Historical receipts use their original timing scope. Stress rotates 64/127/17/1/8193 for ten minutes. Apply timing scope to each callback in that common sample history. [Owner decision](status/DECISION_LOG.md) · [Stage 09.3](status/STAGE_09_3_I1_FINAL_QUALIFICATION.md)

## Stage 10 isolated pitch replay

Run the release executable from the repository root. The historical command compares each field to the frozen CSV. The separate final command compiles the private production source into the validator, grades each acquisition and follow row, runs the licensed and synthetic diagnostics and publishes schema 3 artifacts. Public inspection reopens the row inventory and checks the frozen eligibility fingerprint. [Pitch specification](../architecture/ELECTROBOW_A2_FINAL_PITCH_SPECIFICATION.md)

```sh
"$v" pitch-compare build/validation-migration/reference
"$v" pitch-final
"$v" inspect pitch-final
```

Open the published run directory for rows.jsonl, oracle.json, timings.json, probes.json, lifecycle.json, licensed.json, tab-separated pitch tracks and two isolated O2 WAVs. Each track uses inclusive host-sample timestamps. A blank Hz field records withheld evidence. The Q WAVs are read in place from ThirdParty/q/test/audio_files. The licensed audition sources and their credits travel together. The independent historical and final producers own separate receipts.
