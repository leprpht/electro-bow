# Review 8.4 · Final I1 implementation authorization

**28 November 2026. R82-3 and R82-4 close at the offline Rust boundary. Private isolated production Rust I1 implementation is authorized.** Review 8.3's closure of R82-1, R82-2 and R82-5 stands. [Review 8.3](REVIEW_08_3_I1_CONTRACT_CLOSURE.md) · [Stage 08.4 submission](STAGE_08_4_I1_FINAL_CLOSURE.md)

## Reviewed revisions

Reviewed clean entry `38077d1d2b2afb890e4725c0ea1b9c0397e1053f`, executable source `bd7ba6d013a941544424be01d8ecddf79267a8ae` and documentation handoff `9bff23eb623a11ae19d6a97e297ed15c4af73afd`. The actual diff touched only documentation and the offline Rust validation workspace. The production DSP, guide/M4–M6/M5/O1/O2 carrier, native plugin, UI, public ABI, and build and release inputs matched the entry. The tracked historical Python and independent offline C++ sources matched byte for byte. Review V1.1 remains the authority for permanent validation. [I1 specification](../../architecture/ELECTROBOW_I1_SOURCE_IDENTITY_SPECIFICATION.md) · [I1 matrix](../I1_ACCEPTANCE_MATRIX.md#stage-084-prepared-storage-and-dependent-results) · [Review V1.1](REVIEW_V1_1_RUST_VALIDATION_CLOSURE.md)

## R82-3 · Closed · Prepared expiry

`PreparedAcquisition::new` evaluates the ceiling of 3a/(25b) from the exact binary64 sample-rate ratio a/b and initializes one immutable `u64`. Both chronological replay and the stereo schedule read that prepared field in the pending-expiry predicate, after gesture processing and before confirmation. Pick or change sets the pending anchor. Reset clears the acquisition state and retains prepared timing. A new preparation computes the count for its rate. Confirmed expiry continues to use its own inclusive through-tick. [Chronological replay](../../../tools/validation-rs/src/identity/clock.rs) · [Stereo clock](../../../tools/validation-rs/src/identity/stereo_clock.rs)

| Rate in Hz | Prepared interval | Event boundary |
|---:|---:|---|
| 48,000 | 5,760 | At elapsed 5,759 launch succeeds. At 5,760 and 5,761 it is rejected. |
| 192,000 | 23,040 | Exact prepared value asserted in the executable layout. |
| 32,008.333333333336 | 3,842 | At elapsed 3,841 launch succeeds. At 3,842 it is rejected. |

The proposed field is `shared.acquisition_expiry_ticks`, one eight-byte word with eight-byte alignment and prepare lifetime. At the maximum layout it occupies byte offsets [4,544, 4,552), immediately after `ramp_ticks`. Executable assertions checked placement, exact intervals and ceilings. An independent exact-rational calculation agreed at all 43 scanned entries. An independent walk verified all 450 field ranges, with the original 449 identical after shifting subsequent offsets by eight bytes. Immediately below 192 kHz the layout totals **60,944 analysis/control bytes** and **717,392 total bytes**, leaving 4,592 and 121,468 bytes under the respective 65,536 and 838,860 ceilings. The submitted compiled expiry-bypass control failed at `elapsed acquisition eligibility`. [Executable layout](../../../tools/validation-rs/src/identity/layout/prepared.rs) · [Independent byte and rate audit](../../../build/review-08-4/layout-audit.json) · [Fresh events](../../../build/review-08-4/focused/i1-events/run-TciCdA/evidence.json) · [Compiled controls](../../../build/stage-08-4/final/qualification/run-hrcN70/children/i1-transaction-mutants/run-2jWzhr/mutations.json)

## R82-4 · Closed · Required evidence

Schema 3 inspection checks receipt and artifact identities before grading the report. Both the public command and active I1 ingestion reach the same semantic check. It requires exactly `joined`, `withdrawal`, `packed`, `arithmetic` and `layout`. It compares each complete section with the locally replayed and independently graded fixture, including five stereo cases with 20 columns, ten withdrawal rates, seven packed/QR cases, 18 arithmetic fault cases and the full field map. It separately grades the five run-local trace digests against the replay. [Publication reader](../../../tools/validation-rs/src/publication.rs) · [Active consumer](../../../tools/validation-rs/src/identity/evidence_controls.rs) · [Contract grader](../../../tools/validation-rs/src/identity/stereo/closure.rs)

I copied each passed contract, changed `results.joined` to null, preserved all traces, updated the evidence SHA-256 in both `current.json` and the run receipt, and independently checked the resulting artifact digests. All 15 producers were available to each active consumer. The Review 8.3 executable ran against its matching entry checkout.

| Probe | `inspect i1-contract` | Active `i1-evidence` |
|---|---|---|
| Review 8.3, null joined | Exit 0 | Exit 0 |
| Corrected, null joined | Exit 1, `required i1-contract section joined` | Same |
| Corrected, missing arithmetic or Boolean withdrawal | Exit 1 at the corresponding required section | Same |
| Corrected, truncated packed cases, joined cases or layout map | Exit 1 at the corresponding graded section | Same |
| Corrected, unchanged report with optional nulls | Exit 0 | Exit 0 |

The positive report retained null measured stack and allocator overhead, and null damaged-lane and detection observations for the ordinary stereo case. The fresh active consumer linked 15 producers and rejected all 16 existing report and waveform controls. The permanent Cargo publication test also rejected a coherently rehashed altered trace at the trace-specific predicate. [Independent reader audit](../../../build/review-08-4/reader-audit.json) · [Fresh active evidence](../../../build/review-08-4/independent-corrected/i1-evidence/run-WoMPEI/evidence.json) · [Cargo results](../../../build/review-08-4/cargo.log)

## Focused checks and reused qualification

Fresh Release `i1-contract` (`run-VdHE4l`), `i1-layout` (`run-7pgfKZ`) and `i1-events` (`run-TciCdA`) passed and reinspected under the Python-denying profile. Both workspaces passed formatting, strict all-target Clippy, and locked offline debug and Release tests. Each profile passed 89 production and ten validation tests. The existing manual O1 timing and packaged recording checks retain the evidence reviewed in Review 8.3. [Fresh contract receipt](../../../build/review-08-4/i1-contract-inspected.json) · [Cargo log](../../../build/review-08-4/cargo.log) · [Review 8.3 regression boundary](REVIEW_08_3_I1_CONTRACT_CLOSURE.md#rust-qualification-and-regressions)

Reused the submitted complete Release run `run-hrcN70` after public reinspection. Its run-local executable and the local build match SHA-256 `e2593a5b06a21b87b7581ffb90b1619a4534c697de8aaa9ba3f28a833829f51b` on Rust 1.100.0, arm64 macOS. Independently recomputed the 98-file source digest and all 131 runtime input digests. The inspector verified the 992 terminal artifact entries and the run-local executable, child revisions and receipts. The frozen checkout is at `fcc272f8ec7a0472917c1e787edbd2918dcc3ae0`. The complete receipt records 44 passing producers, 14 frozen comparisons, 886.00 seconds and zero unresolved artifacts. [Identity audit](../../../build/review-08-4/qualification-audit.log) · [Inspected terminal receipt](../../../build/review-08-4/qualification-inspected.json) · [Frozen comparisons](../../../build/stage-08-4/final/qualification/run-hrcN70/comparisons.json)

The recorded DSP boundaries retain 108 stationary passes and nine historical unsafe rejections, 700/700 motion cells on each of off-depth and actual delivery, the existing A2 classifications across 40,350 pitch rows, and the authorized single Stage 08 archive equivalence among 105 I1 artifacts. The packaged bounds remain 2.98023224e−8 FS maximum neutral difference, 1.17129312e−38 FS wet ABI/plugin difference and zero saved-state partition error. Baseline injected S4a retains its independent authority. [Qualification results](../../../build/stage-08-4/qualification-summary.json) · [Review 8.2 boundaries](REVIEW_08_2_I1_STREAMING_QUALIFICATION.md#final-authorization)

## Authorized implementation and remaining gates

Proceed with private isolated Rust I1 under injected controls. The isolated exit retains Review 8.2 and 8.3's numerical equivalence against independent samples, QR and the corrected joined oracle. Cover the unchanged stationary and motion outcomes, four actual O2 banks, captures, signed cache, lane faults, same-call commit ownership and alternate stereo collisions, including empty and oversized partitions. Measure actual prepared payload under both ceilings and report stack and allocator overhead separately. Count zero heap allocations, reallocations and frees during tick, reset, replacement and oversized slices. Require nonzero active subnormals, exact-zero inactive and silent work, and an active-subnormal/silence median ratio at most two.

Measure optimized stereo on a documented performance core for at least 60 seconds per rate/block/activity and ten minutes of stress. Cover 192 kHz/1 at 5.2083 µs, dual close, close/trial, FIR/A2 coincidence, launch, reset and late fault. Report p50/p99/p99.9/max, compiler, hardware, harness overhead and each miss. Require zero DSP-caused misses, mean stereo CPU below 10% at 48 kHz/64 and 20% at 192 kHz/64, and p99.9 below half a block for B≥16. Actual memory, heap, denormal, partition and timing evidence belongs to that implementation exit. Offline contract reinspection requires a local Rust toolchain and temporary trace space.

Controlled recordings, owner listening, pickup calibration, final A2, live controller integration, supported S5, integrated V18–V22 and release retain their separate gates. [Review 8.2 isolated exit](REVIEW_08_2_I1_STREAMING_QUALIFICATION.md#bounded-work-and-next-rust-exit) · [Review 8.3 readiness boundary](REVIEW_08_3_I1_CONTRACT_CLOSURE.md#implementation-readiness-and-next-direction)
