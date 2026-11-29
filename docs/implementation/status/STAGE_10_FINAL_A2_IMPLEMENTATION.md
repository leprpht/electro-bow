# Stage 10 final A2 implementation and Review 10 submission

## Scope and revisions

Entry was clean at `9147dfcb5fbb04d1326a2153048f8dfc2f63f4fb` on `feature/bowed-string-engine`. The final executable revision is `d48c2e019c3b62eebcdf246dc77ddb00843b17cd`. The subsequent handoff commit contains documentation only. The selected Review 9.4 DSP tree was `8051f5db2b28a48452b00c040fb04ab4b0eae629`. The I1 source subtree remains `92effdc747414afd23d2f9becd501517eb09dd26`. The new production files form a private lane with no caller in shipping processing. The validator compiles the actual selector source and reuses the prepared FIR implementation.

The owner authorized independent A2 and an accelerated path to a playable voice controller and basic articulation. ElectroBow 1.7.0 preview requires a separately approved experimental integration and acceptance contract. Stable 1.7.0 retains formal qualification. Review 9.4's actual B≥16 envelope, full functional 32–192 kHz and B=1…15 support, historical timing failures, 421 outstanding sustained cells, 600-second continuous mixed stress and missing passing parent remain open at their respective boundaries. [Review 9.4](REVIEW_09_4_I1_CONTROLLED_QUALIFICATION.md)

## Mathematical selection and implementation

The pre-implementation selection retained A1 and YIN differences and introduced fractional-delay verification of competing CMND troughs. The squared difference at a half-period is sensitive to the odd harmonics. A true repetition fits all partials. The .001 improvement margin favors the shortest supported period among nearly equivalent repetitions. On the first complete run five rows failed because the coarse fit suppressed the correct short-period trough. Measuring precise fractional matches before the depth gate restored them. The subsequent common-period double-stop probe exposed a false 110 Hz observation. A fundamental projection eliminated it. A fixed Hann aperture lost coverage on 17 weak-fundamental cases. An integer-period aperture removed that leakage. These were successive measurements of the same candidate. [Final equations and evidence interface](../../architecture/ELECTROBOW_A2_FINAL_PITCH_SPECIFICATION.md) · [Production lane](../../../rust/dsp/src/instrument/a2.rs)

The frame reports generation, support interval, inclusive host tick, validity, rejection reason, optional voiced Hz, quality, fast level, and separate start/follow bits. Stage 11 must apply its level gates, onset and continuity confirmation before acting. Start/follow bits alone never issue a receipt. Allocation of source serials remains with its existing owner. A3 owns changes, repicks, holds, releases and gesture priority.

## Frozen comparison and direct oracle

At entry the authoritative Rust differential compared 40,350 rows from 6,725 fixtures to the frozen CSV. Every original classification matched. Frozen input fingerprint `08c856c64164aaf2e7b38f7ff01f8d476a990adc9320a6704cddca2f27acf798`; original CSV SHA-256 `a3a80badc95855f9fcaa92180ca61a9c2b375d3d4e7b1a1ff086e819fe3bc242`. The historical integer rule retained its 200/200 and 199/199 octave-low errors. Deepest-first retained 30,292 named and 9,818 six-harmonic sweep gross errors. The frozen comparator retained its historical predicates. Public inspection of the historical receipt used the matching entry checkout because schema 3 checks runtime file identities. [Historical receipt](../../../build/validation-migration/rust/pitch-compare/run-Fa3CZe/receipt.json) · [Original classifications and counts](SPECIFICATION_SIGNOFF.md)

The new run checked 175,924 scored hops, 13,450 acquisition/follow rows, per-input hashes and the independently frozen window/level-eligibility inventory. The reference computes chronological FIR samples, full W-pair sums, fractional projections, trough selection, depth and pitch from input. It uses direct trigonometry for the fundamental projection. Timestamps, support, valid scored frames, level eligibility, Hz availability and start/follow decisions matched. Maximum absolute differences were 5.33e−13 FS² in d, 1.48e−6 in normalized differences for cumulative energy above 1e−8, 2.28e−13 Hz and 8.27e−12 in Q. The d gate is <1e−8 FS². Conditional CMND checks avoid division-amplified roundoff at the silence floor. Final decisions are checked there too. The new intermediate tolerances remain subject to independent review. [Oracle measurements](../../../build/validation-migration/rust/pitch-final/run-kpBleS/oracle.json)

## Pitch accuracy and coverage

Both final modes accepted all 120,421 eligible labeled stationary, harmonic, onset and counterexample hops, with zero gross errors. Across those cases the worst median was 0.188 cents and the worst p95 was 1.708 cents. Fitted-first accepted 120,389 of those hops and had 4,192 gross errors per mode. The named cohort retained 66,890/66,890 and the ten-rate six-harmonic sweep retained 39,600/39,600. Each of the three harder 48 kHz sweeps accepted 3,760/3,760. All 10,200 open-level unpitched windows withheld both forms of evidence. [Full per-case rows](../../../build/validation-migration/rust/pitch-final/run-kpBleS/rows.jsonl)

| Registered start witness | Historical outcome | Final outcome |
|---|---|---|
| 48 kHz / 1230.77 Hz and 34.3 kHz / 1318.51 Hz, six harmonics | Integer-first missed all 399, fitted-first recovered all | Full coverage, median 0.080 and 0.079 cents |
| 110 Hz, dominant second, .35 FS | Fitted 220.055 Hz, 200/200 gross | 110.000 Hz median, 200/200 accepted |
| 711.111 Hz, dominant second | Fitted rejected 8/8 | 8/8 accepted, 0.060 cents median |
| 1066.67 and 1230.77 Hz, weak fundamental | Fitted gross on 8/8 at each | 8/8 at each, 0.105 and 0.188 cents median |
| 1185.19 and 1280 Hz, bright | Fitted medians 12.656 and 14.512 cents | 0.001 and 0.153 cents median |

## Expressive and ambiguous evidence

| Registered trajectory | Coverage | Emission RMS, cents | Lag, ms | Aligned RMS, cents | Modulation |
|---|---:|---:|---:|---:|---|
| 196 Hz triangular bend | 90/90 | 11.60 | 12 | 0.88 | 200 cents in 200 ms |
| 196 Hz vibrato | 400/400 | 9.46 | 12 | 0.50 | 5.00 Hz, 34.71 cents |
| 440 Hz vibrato | 400/400 | 8.36 | 11 | 0.40 | 5.00 Hz, 34.74 cents |

All three had zero gross errors. The clean and noisy low-E onsets each accepted 266/266, first at 34.979 ms in the registered post-33 ms scoring window. Supplemental 400-cent slides over 60 and 400 ms both retained 130/130 frames, with no gross jumps. Unaligned p95 was 78.25 and 12.30 cents. In the from-reset slide scenarios the first starter was at 34.98 ms and first compatible pair at 39.98 ms. These times precede any actual controller or audible wet onset. [Slides and boundary probes](../../../build/validation-migration/rust/pitch-final/run-kpBleS/probes.json)

Three steady double stops (196+277.18, 196+246.94 and 220+330 Hz) withheld pitch on all 540 scored hops. A pure 1800 Hz signal withheld all 180. The 220+440 Hz harmonic control accepted the audible 220 Hz on all 180. **Close-unison limitation:** 110+120 Hz produced starter evidence on 108/180 hops, withheld on 72 and explicitly classified 36 as ambiguous. This input is also an amplitude-modulated single sinusoid. The finite aperture and fundamental test cannot reliably identify the source count. Review must decide whether this behavior is acceptable for the monophonic preview target. If an always-reject requirement applies to this witness, it conflicts with accepting an identical monophonic waveform. A narrower controller experiment can evaluate launch and release through its beat troughs.

## Guitar DI and engineering auditions

The seven Q recordings have no independent per-hop pitch labels. Across 10,014 level-eligible hops, start coverage fell from 9,511 to 9,400 and follow from 9,636 to 9,405. Of 614 final non-starts, 216 carried Ambiguous, 393 NoPeriod and five follow-only evidence. The largest start-coverage reduction was 56 frames on the Low E recording. Start first appeared there at 1.272 s from file start versus 1.033 s for fitted-first. File-relative times include leading and low-level input. The changed coverage and later opening deserve musical review. The TSV gives every scored tick, level, confidence, decision and rejection reason. Source WAVs remain at their original vendored paths. [Q pitch tracks](../../../build/validation-migration/rust/pitch-final/run-kpBleS/di.tsv) · [Q fixture provenance](../ACOUSTIC_VALIDATION_PLAN.md)

The local diagnostic package also contains original FreePats E2, Guitar-TECHS G3 and Guitar-TECHS bend excerpts, their container hashes, attribution and per-hop tracks. The two nominal-note median offsets were −5.82 and +1.17 cents. The bend is exploratory. The audition renderer feeds level-eligible starter Hz to the isolated guide/O1/O2 renderer, holds the last Hz, uses fixed speed and force and starts one stroke after leading silence. It exercises no live controller, I1 capture or shipping route. [Licensed measurements](../../../build/validation-migration/rust/pitch-final/run-kpBleS/licensed.json) · [Credits](../../../tools/validation/fixtures/acoustic/ATTRIBUTION.md) · [FreePats E2 audition](../../../build/validation-migration/rust/pitch-final/run-kpBleS/bowed-fsbs-E2_s1_soft_01.wav) · [Guitar-TECHS G3 audition](../../../build/validation-migration/rust/pitch-final/run-kpBleS/bowed-techs-P1-132.wav)

## Partition, lifecycle and resources

Single samples, regular B=64 and repeating [0,1,17,127,8193] produced identical frames. Independent peer silence, reprepare and reset at host 48001, NaN/infinity contamination, silence, note returns, dominant third harmonic and low/high transitions passed. The 399-frame lifecycle replay recovered 196 Hz 20.83 ms after signal return. Forty fractional and exact rate-boundary probes passed. [Lifecycle](../../../build/validation-migration/rust/pitch-final/run-kpBleS/lifecycle.json)

Apple M2 Pro, arm64 macOS, Rust 1.100.0 optimized Release. Each one-lane workload ran for one second through dominant second, bright six harmonics, a double stop and silence. All four rates measured zero live allocations, reallocations and frees including reset. The worker stack watermark including startup was 832 bytes. Ordinary cost is mean per tick across timed runs of D−1 ordinary samples. Individual ordinary medians fell below timer resolution. Emission/hop/selection are separate wall-clock observations, with the selection-only measurement replaying the same state. Prepared bytes include requested heap payload and the lane descriptor. [Focused timing records, including B=1/16/64/127 maxima](../../../build/validation-migration/rust/pitch-final/run-kpBleS/timings.json)

| Host Hz | Prepared bytes/lane | Ordinary ns | Emission median ns | Hop median ns | Selector median ns | Worst observed hop ns |
|---:|---:|---:|---:|---:|---:|---:|
| 32000 | 20600 | 9.6 | 84 | 2084 | 1666 | 3084 |
| 39999 | 24920 | 9.7 | 84 | 2625 | 2083 | 6250 |
| 48000 | 21496 | 8.7 | 125 | 2209 | 1708 | 6417 |
| 192000 | 29560 | 7.1 | 375 | 2500 | 1708 | 3291 |

The prepared isolated lane duplicates work and history owned by I1's A1/A2 measurement boundary. Simply adding two lanes to the reviewed 61,024-byte analysis allocation would exceed 65,536 bytes. Before live connection, reconcile shared FIR/difference ownership and fractional-history storage and measure the combined allocation. Integrated stereo timing and V21 retain their separate gates.

## Receipts and proposed decision

Final schema 3 receipt `run-kpBleS` passed producer and public inspection, source SHA-256 `c8d378cd14c3b0e4f6263c13176a2698aa8cb1e889dcbf5be6c7f3fd2b9140b2`. The inspector rejoins Q decisions to aggregate rows and the producer exercises withdrawn coverage, absent frequency, hidden octave metrics and omitted-case controls. Release tests passed for 88 DSP unit tests and three query tests with one existing ignored test, six validator unit tests and five publication tests. The full frozen aggregate and unrelated I1 performance matrices were reused at their existing dispositions. [Final receipt](../../../build/validation-migration/rust/pitch-final/run-kpBleS/receipt.json) · [Reproduction](../VALIDATION_RUST_GUIDE.md#stage-10-isolated-pitch-replay)

**Proposed Review 10 disposition:** qualify the isolated candidate for the specified labeled monophonic accuracy, expressive tracking, finite handling, clocks and bounded private replay. Review the close-unison evidence and reduced recorded-DI coverage explicitly before authorizing Stage 11 consumption. Preserve the separate combined memory, live controller, experimental integration, preview and stable release decisions. Independent review is pending.
