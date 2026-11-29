# Stage 08.4 · Prepared acquisition expiry and required I1 evidence

**28 November 2026 · Submitted for independent Review 8.4.** The offline clock now owns and consumes the prepared pending-acquisition interval. Both public inspection and active I1 ingestion reject the coherently rehashed null-joined report. Review 8.4 owns the decision on isolated Rust I1 implementation. [Independent findings](REVIEW_08_3_I1_CONTRACT_CLOSURE.md)

## Revision and evidence identity

Entry was `38077d1d2b2afb890e4725c0ea1b9c0397e1053f` on `feature/bowed-string-engine`, clean and at its remote-tracking tip. Final executable and test revision is `bd7ba6d013a941544424be01d8ecddf79267a8ae`. The commit introducing this handoff contains documentation only. The qualified Release executable has SHA-256 `e2593a5b06a21b87b7581ffb90b1619a4534c697de8aaa9ba3f28a833829f51b`, built with Rust 1.100.0 for aarch64-apple-darwin. Source changes are confined to the offline Rust validation workspace. [Qualified producer provenance](../../../build/stage-08-4/final/qualification/run-hrcN70/children/i1-contract/run-V84wd0/provenance.json)

## R82-3 · Prepared expiry

`shared.acquisition_expiry_ticks` occupies one eight-byte, eight-aligned `u64`. For a finite supported sample rate represented exactly by a/b, preparation uses the existing rational ceiling of 3a/(25b). Both lanes use the interval for the lifetime of that preparation. A reset clears the acquisition while retaining the interval. A new preparation recomputes it. After the tick's gesture handling and before confirmation, pending work expires when `tick − pending_anchor >= acquisition_expiry_ticks`. Confirmation supplies its own inclusive through-tick. The adjacent `ramp_ticks` retains its 5 ms meaning. [Clock and exact arithmetic](../../../tools/validation-rs/src/identity/clock.rs) · [Field map](../../../tools/validation-rs/src/identity/layout/prepared.rs)

| Prepared rate, Hz | Expiry, host ticks | Analysis/control bytes | Total bytes |
|---:|---:|---:|---:|
| 32,008.333333333336 | 3,842 | 45,760 | 702,208 |
| 48,000 | 5,760 | 47,168 | 703,616 |
| 192,000 | 23,040 | 59,840 | 716,288 |
| 191,999.99999999997 (maximum layout) | 23,040 | **60,944** | **717,392** |

At the maximum, the expiry word occupies bytes [4,544, 4,552). Left, right and exclusive work start at 4,680, 32,440 and 60,200. A separate audit walked all 450 typed ranges, checked the preceding 449 against Review 8.3 after accounting for the inserted word, and calculated every scanned expiry independently from the exact rate ratio. The two margins are 4,592 and 121,468 bytes against the existing ceilings of 65,536 and 838,860. At 48 kHz the launch witness accepts 5,759 and rejects 5,760 and 5,761. The uneven-rate witness accepts 3,841 and rejects 3,842. Existing coincident timeout, reset and lost-support fixtures retain their priorities. [Independent layout audit](../../../build/stage-08-4/layout-audit.json) · [Measured event witnesses](../../../build/stage-08-4/final/qualification/run-hrcN70/children/i1-events/run-gCDnQw/evidence.json)

## R82-4 · Required evidence at both readers

The schema 3 reader first checks strict JSON, receipt and artifact hashes, run, suite and provenance. For the corrected contract it requires exactly the five registered sections. It checks every case and nested field against a locally generated reference from the existing corrected contract and independent graders. The reference includes five 20-column emission traces, ten withdrawal rates, seven packed/QR cases, eighteen arithmetic cases and the full prepared layout. The reader hashes each expected trace in the inspected producer's own directory and checks it against the corresponding graded trace. It caches only the reference within that process. A missing section, incorrect disposition or incomplete trace has its own semantic rejection after receipt verification. [Field and case inventory](../I1_ACCEPTANCE_MATRIX.md#stage-084-prepared-storage-and-dependent-results) · [Dependent reader](../../../tools/validation-rs/src/publication.rs) · [Reference replay](../../../tools/validation-rs/src/identity/stereo/closure.rs)

Both reproductions copied a passed contract, changed only `results.joined` to JSON null, preserved every emitted trace, and updated the evidence SHA-256 in both `current.json` and the run's `receipt.json`. [Copy and digest audit](../../../build/stage-08-4/rehash-audit.json)

| Reader | Entry executable, copied run `run-8O4BmF` | Corrected executable, copied run `run-V84wd0` |
|---|---|---|
| `inspect i1-contract` | Exit 0, reported passed | Exit 1, `required i1-contract section joined` |
| `i1-evidence` with the other producers available | Exit 0, `run-hN6iac` passed | Exit 1, `run-dOMj4B` failed at the same predicate |

The unchanged corrected report passed both readers with explicit null stack and allocator observations. The public reader rejected missing arithmetic, boolean withdrawal, empty packed and layout sections, a missing joined case, a changed q in the detection commit, a late neutral tick, a false QR veto, a wrong stored-maximum fault owner and a truncated field map. The permanent Rust integration test also coherently rehashes an altered emitted trace and requires the trace-specific rejection. [Entry inspection](../../../build/stage-08-4/before-inspect.json) · [Entry consumer](../../../build/stage-08-4/before-evidence.log) · [Corrected probe outcomes and hashes](../../../build/stage-08-4/reader-proof.json) · [Rust publication controls](../../../tools/validation-rs/tests/publication.rs)

## Focused and complete qualification

The standalone corrected contract passed and reinspected as `run-d0MyOj`. Both workspaces passed formatting, locked offline strict all-target Clippy, and debug and release tests under the Python-denying profile. Each profile passed 89 production and ten validation tests. The existing manual O1 timing and packaged recording tests retain their independently reviewed evidence. [Focused receipt](../../../build/stage-08-4/contract-inspected.json) · [Production Cargo checks](../../../build/stage-08-4/cargo-0.log) · [Validation Cargo checks](../../../build/stage-08-4/cargo-1.log) · [Unchanged independent checks](REVIEW_08_3_I1_CONTRACT_CLOSURE.md#rust-qualification-and-regressions)

Before aggregate execution, the root and native-host CMake cache source/build paths matched this checkout. The native host configured and built in its verified Release directory. The qualification subprocess profile denied direct execution of /usr/bin/python3. The complete command used the existing frozen reference at `build/validation-migration/reference`. [CMake preflight](../../../build/stage-08-4/native-preflight.log) · [Python execution probe](../../../build/stage-08-4/python-block.log) · [Reproduction commands](../VALIDATION_RUST_GUIDE.md#stage-084-focused-qualification)

Complete frozen qualification `run-hrcN70` passed in 886.00 seconds. The terminal receipt binds 44 fresh producers and all 14 frozen comparisons to the qualified executable and revision. The unresolved artifact map is empty. [Inspected terminal receipt](../../../build/stage-08-4/qualification-inspected.json) · [Run-local comparison inventory](../../../build/stage-08-4/final/qualification/run-hrcN70/comparisons.json) · [Audited qualification results](../../../build/stage-08-4/qualification-summary.json)

| Regression boundary | Observed disposition |
|---|---|
| Stationary V17 and seven-rate motion | 108 stationary depth passes and nine historical unsafe rejections. Off-depth and actual delivery each passed 700/700 cells. |
| Withdrawal, signed delivery, A4 and phase | The 48 kHz revocation reached exact neutral at tick 6,119. All five stereo comparisons had zero normalized error. The 18 arithmetic cases passed. The compiled late-neutral and half-product mutations failed at their registered predicates. |
| Capture, evidence and ownership | Clock, event, capture and transaction producers passed. The compiled expiry bypass failed at `elapsed acquisition eligibility`. Active evidence linked 15 producers and rejected all 16 historical report/waveform controls. |
| Historical artifacts and known A2 failures | Of 105 I1 artifacts, 73 matched byte-for-byte, 31 matched their measured fields with invocation-local renderer identity, and one retained the approved Stage 08 one-ULP archive disposition. All 40,350 historical pitch rows compared with their existing classifications. |
| Native package | Maximum neutral difference 2.98023224e−8 FS, wet ABI/plugin difference 1.17129312e−38 FS, zero saved-state partition error. |

## Independent decision requested

Review the prepared slot and expiry witnesses, the two reader exits, and the inspected complete receipt. Upon acceptance of R82-3 and R82-4, authorize private isolated Rust I1 implementation under the existing Review 8.2 exit criteria. Review 8.3's decisions on R82-1, R82-2 and R82-5 stand. [Review 8.2 isolated exit](REVIEW_08_2_I1_STREAMING_QUALIFICATION.md#bounded-work-and-next-rust-exit)

The layout is a proposal. Actual prepared allocations, stack frames, allocator overhead, callback heap counts, partition and subnormal behavior, same-call integration and optimized stereo timing require the isolated implementation. Contract reinspection requires a local Rust replay toolchain and temporary trace space. This submission qualifies the offline fixtures on the recorded platform. Live A2/tracking, controlled source identity, listening, supported S5, production integration and release retain their existing gates. [Review 8.3 readiness boundary](REVIEW_08_3_I1_CONTRACT_CLOSURE.md#implementation-readiness-and-next-direction)
