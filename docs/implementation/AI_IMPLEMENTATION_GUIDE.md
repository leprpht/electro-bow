# Start here to implement bowed ElectroBow

## Local 1.7.0 candidate

Begin a review at the JUCE instrument callback, then follow Rust instrument ingestion, A2, A3 and the live I1 stereo tick. The legacy graph serves other preparable rates and is needed for compatibility. The local artifact and eight paired auditions can be tested from a fresh extraction. Use the recorded build and runner revisions when reproducing evidence. The owner retains independent review, listening and publication decisions. [Integrated graph](status/STAGE_11_12_INTEGRATED_ENGINE.md) · [Release handoff](status/ELECTROBOW_1_7_0_RELEASE_READINESS.md)

Build a real-time guitar audio effect. The input supplies a continuous pitch trajectory and evidence of a stroke. The virtual bow keeps doing work on a modeled string as the pick decays. The direct guitar, its amplitude and spectral balance retain aspects of the player and pickup. One voice per audio channel is the release scope. All analysis, gesture state, fractional delays, contact, mixing and memory ownership belong in Rust.

## Which document decides what

| Implementation question | Authoritative reference |
|---|---|
| Which handle actually runs in the VST3? Which code and tests serve other callers? | [Existing DSP audit](../research/EXISTING_DSP_AUDIT.md), especially the callback trace |
| What came from STK, Faust, Woodhouse, YIN and DDSP? Which reference code can be reused? | [Reference research and licenses](../research/BOWED_STRING_REFERENCE_RESEARCH.md) |
| What gets read/written on every sample? Which friction root, phase correction and startup state are required? | [Bowed-string mathematics](../architecture/BOWED_STRING_MATHEMATICS.md), M2–M7 |
| How are Hz, confidence, dynamics, stereo, note transitions and old controls handled? | [Target architecture](../architecture/ELECTROBOW_TARGET_ARCHITECTURE.md), A1–A4 |
| What is the next reviewable change and what must it preserve? | [Migration plan](ELECTROBOW_MIGRATION_PLAN.md), steps 1–7 in dependency order |
| What numerical tolerances, CPU budgets and listening evidence qualify a change? | [DSP validation plan](DSP_VALIDATION_PLAN.md), V01–V22 |

Earlier architecture notes describe prior instruments. The audit pins the base revision and distinguishes historical behavior from the new specification. Verify the actual call graph again if implementing on a later revision.

## Rules for implementation

1. Start with the production baseline. Add the contact, guide and tracker in isolation. Connect them to JUCE only after the controller and output branch work through the Rust harness. Keep each increment buildable.
2. Follow M2's **round-trip** delays and read-before-write convention, M3's **actual-slip** solve, M4's **finite initial history** and M6's force/energy checks. The stick/slip state is per voice. Seed only at a confirmed launch under zero wet gain. Listen and measure the uncolored bridge output before mixing it with direct guitar.
3. Observe pre-swell input and publish candidates on the decimated sample clock. Continuous Hz, confidence loss, unsupported chords and requested rearticulation each have a defined path in A2–A3. Apply the finite hold and release even when a host delivers silence in tiny chunks.
4. Keep the six host IDs, EBOW state readers/writer, bypass ramp, neutral reconstruction, mono/stereo layouts, linked protection and legacy filter-bank ABI. Preserve input-before-output borrowing. No new UI or MIDI conversion. Do not run aubio/STK, neural inference or DSP callbacks in C++. No block-relative clocks, unbounded root finder, runtime allocations or locks.
5. Random texture belongs only to the bounded output coloration. A sustained sine, repeating generated saw, looped input, extra resonator feedback, automatic makeup or final limiter used to impersonate stable bow motion would invalidate the energy and release tests.
6. Run all existing Rust tests and every clause executable at the current observation boundary in the migration validation matrix. Record downstream clauses as pending until their modules exist. Consult the current per-stage authorization before implementing a selector or changing production routing. When production routing changes, also run the processor and packaged VST3 tests, including preset recall, block partitions and active-voice allocation checks. Identify pre-limiter and post-limiter signals in reports. Measure pitch acquisition and host-reported latency separately. Apply the Stage 09.3 timing scope to the actual callback length and retain small-block functional coverage.

An agent can accept an equation or a regression test with numerical evidence. Accepting the *sound* requires the three brief V22 listening comparisons. Record failures against the named fixture before tuning a threshold or changing the physical model.

Current decisions and replay commands are in [specification sign-off](status/SPECIFICATION_SIGNOFF.md). The [validation ownership matrix](ELECTROBOW_MIGRATION_PLAN.md#validation-ownership) governs dependencies.

## Permanent validation tooling

Use Rust for production DSP and by default for permanent validation and numerical tooling. Extend the [standalone Rust validation workspace](VALIDATION_RUST_GUIDE.md) for future qualification. Keep independent expected-value mathematics, fixture eligibility and existing acceptance bounds. Keep validation dependencies outside the shipping plugin. Each new requirement needs an executable check and behavioral negative controls.

Rust is ElectroBow’s authoritative validation infrastructure. Use direct Cargo and CMake for Python-free development. Use the Rust `o2-qualification` command for the standalone electrical exit and `qualification build/validation-migration/reference` for the complete frozen comparison and artifact gate. Inspect the resulting receipts with the same CLI. Keep all existing Python validation and independent offline C++ files in place for historical replay and comparison, with no parallel maintenance requirement. Temporary Python studies, notebooks, plots and reference comparisons remain appropriate. Record their environments when their results become evidence. [Qualification commands](VALIDATION_RUST_GUIDE.md#qualification-commands) · [Cutover decision](status/REVIEW_V1_1_RUST_VALIDATION_CLOSURE.md)

Stage 08.3 submits the corrected offline transaction and Rust qualification evidence. Independent Review 8.3 decides whether private isolated I1 implementation may begin. Baseline injected S4a retains its existing authorization. [Review handoff](status/STAGE_08_3_I1_CONTRACT_CLOSURE.md) · [Review 8.2 authority](status/REVIEW_08_2_I1_STREAMING_QUALIFICATION.md#final-authorization)

## Current I1 qualification authority

Use private direct FIR with localized rolling lag and rebase. Grade registered mandatory timing on the actual outer callback size B≥16. Preserve every smaller valid call, its sample clocks and diagnostic measurements. Measure isolated stereo first. Future integrated V21 includes the complete ABI, JUCE and packaged callback and host underruns. Preserve the historical evidence and separate review authority. [Owner decision](status/DECISION_LOG.md) · [Stage 09.3](status/STAGE_09_3_I1_FINAL_QUALIFICATION.md)
