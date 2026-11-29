# Stage 09.2 · Bounded private I1 real-time experiment

**29 November 2026. R9-2 remains open for independent review.** The private candidate preserves FIR and capture-to-delivery words. The public reader rejects the Review 9.1 context substitution. At 192 kHz, a final stereo callback with both lanes closing on an A2 hop took at least **6.650 µs on a performance core**, 1.442 µs beyond the one-sample deadline. A pre-emission callback also exceeded it. The sustained matrix and stress exits require a passing short gate. R9-1 and R9-3 retain their independent closure.

## Revisions and measurement boundary

| Role | Identity |
|---|---|
| Clean entry, branch `feature/bowed-string-engine` | `97d2146eb664c5f81a3d7cc91e2db731c9979b31` |
| Final executable source | `237b14a8f9b0589d83d1bc53b3c467ac93af9e03` |
| Production qualification runner SHA-256 | `4a0903e79c19e7d287dd187f4d86a61b2df6765cb4cb1559736aec91ea4bc9fb` |
| DSP rlib linked by the separate final trace diagnostic | `25c6c2c53b5ab6a591d4c61f150d1ab0616c5b0524c93a32e4317f39e35f5c79` |
| Frozen historical reference | `fcc272f8ec7a0472917c1e787edbd2918dcc3ae0` |

Apple M2 Pro, 8 performance and 4 efficiency cores, macOS 26.5.1 (25F80), arm64, rustc 1.100.0 (LLVM 23.1.5). Timing used one interactive-QoS worker. The entry probe used the matching Review 9.1 Release runner. The paired collision diagnostics used the same Release flags, Rust harness and labeled ticks in both builds. Executable builds, mutation suites, native configuration and timing ran in separate intervals. The machine also hosted the OS and IDE. macOS selected the cores. Actual scheduler intervals and core migrations are available for the trace sessions. This host offers no exclusive core reservation. Python execution was denied for the measurements and qualification. [Entry inventory](../../../build/stage-09-2/entry.log) · [Baseline environment](../../../build/stage-09-2/baseline/i1-production-probe/run-tS40Fm/timing-environment.json) · [Final executable identities](../../../build/stage-09-2/final-identities.log)

Review 9.1 had already passed both short B=17 percentile thresholds. Its diagnostic found 956 wall misses, with sufficient non-running time in 918, 14 within uncertainty and 24 above the deadline in running time. Tick 568235, an A2 hop, had a lower bound of 5.858 µs. Tick 1580252, close/trial with FIR/A2, had a lower bound of 6.149 µs. The fresh entry probe and collision measurements below preceded the first production edit. [Review 9.1](REVIEW_09_1_I1_PRODUCTION_REMEDIATION.md) · [Fresh entry distributions](../../../build/stage-09-2/baseline/i1-production-probe/run-tS40Fm/probe.json)

## FIR work and numerical ownership

Each capture owns two inline arrays of 32 binary64 products, one per FIR. Each array has one u64 target. For decimation D the half-filter ends at m=16D. The staged indices are i=m−32,…,m−1 when m>32. On T−1 the lane has already conditioned and stored the sample for that tick. Its history lags i−1 and 2m−i−1 address **T−i** and **T−(2m−i)**. Since i≥1 and i<m, both operands exist by T−1, subject to the same reset-relative positive-zero fill. The implementation stores the rounded product of the prepared coefficient and the rounded pair sum. On T it evaluates the direct prefix from pair zero, adds the staged words individually in ascending i, then adds the center product. At 192 kHz this leaves 352 direct pairs for A1 and 160 for I1 per lane. The smallest I1 filter, D=2, evaluates directly.

The target holds the reset-relative T, with zero as invalid. Each due tick consumes its own matching target once. A missing target takes the full direct path. New preparation starts invalid. Transport reset invalidates the targets before either new-generation sample is processed. The warm-up uses the ring's validity boundary even when earlier generations have filled its storage. Wet retirement leaves source analysis running. Independent lane reset, peer retirement, coincident emissions and wraps are covered. Conditioning, support, group center, acquisition expiry, feature publication, permission and c+1…c+17 trials with c+18 decision keep their previous clocks. [FIR and emission test](../../../rust/dsp/src/instrument/i1/prepared.rs) · [Capture lifecycle and lag test](../../../rust/dsp/src/instrument/i1/capture.rs)

A separate Release replay compiled the **actual entry FIR and final FIR** into one diagnostic. It compared each due word and every emission decision through two independent lane histories at 65 distinct rates, including the seven registered rates, uneven rates and adjacent representable values at the internal decimation boundaries. Signed zeros, signed subnormal spans, arbitrary finite input, infinities, a payload NaN, ring wraps and lane resets yielded **116,212 equal emission words**. The permanent direct-history test compared another 53,871 emitted words. The separate reset test inspected the actual capture slots. [Comparison source](../../../build/stage-09-2/original-words.rs) · [Counts by rate and filter](../../../build/stage-09-2/original-words.tsv) · [Permanent word tests](../../../build/stage-09-2/word-tests.log)

## Measured callback costs

The following samples use the same two launch schedules and the same one-frame stereo processing entry at 192 kHz. Durations are **p50 / p99 / maximum, in µs**. Separate runs sample different host intervals. The raw logs retain counts and every event's miss count. The six-cell probes separately retain nanosecond histograms and individual miss records. [Entry](../../../build/stage-09-2/before-collisions.log) · [Staging only](../../../build/stage-09-2/staged-collisions.log) · [Staging and local lag optimization](../../../build/stage-09-2/after-collisions.log)

| Callback | Count per build | Entry | Staging only | Final |
|---|---:|---:|---:|---:|
| A2 hop | 192 | 2.459 / 3.291 / 5.208 | 2.500 / 3.583 / 3.875 | 2.208 / 2.666 / 2.750 |
| FIR and lag maintenance | 192 | 1.958 / 2.375 / 2.417 | 1.958 / 2.958 / 6.792 | 1.667 / 1.792 / 1.792 |
| close/trial + FIR/A2 | 96 | 3.167 / 4.542 / 4.542 | 3.125 / 3.542 / 3.542 | 2.792 / 3.334 / 3.334 |
| dual closure + FIR/A2 | 96 | 3.542 / 7.791 / 7.791 | 3.542 / 7.041 / 7.041 | 3.167 / 3.834 / 3.834 |
| dual launch | 96 | 0.959 / 1.875 / 1.875 | 1.000 / 26.167 / 26.167 | 0.959 / 1.791 / 1.791 |
| dual replacement + FIR/A2 | 192 | 2.584 / 9.416 / 31.292 | 2.583 / 7.458 / 7.750 | 2.541 / 6.333 / 7.000 |
| due I1 FIR | 192 | 0.917 / 1.250 / 4.917 | 0.958 / 2.916 / 4.833 | 0.917 / 1.083 / 1.083 |
| late signed fault + I1 FIR | 192 | 1.750 / 2.459 / 3.791 | 1.750 / 2.791 / 6.250 | 1.709 / 3.000 / 4.083 |
| ordinary | 192 | 0.583 / 0.708 / 0.709 | 0.584 / 0.916 / 4.500 | 0.584 / 0.750 / 0.750 |
| pre I1 FIR | 192 | 0.584 / 0.750 / 0.750 | 0.708 / 1.167 / 5.875 | 0.708 / 0.833 / 0.834 |
| pre dual FIR | 192 | 0.584 / 0.750 / 2.167 | 0.792 / 1.083 / 1.208 | 0.792 / 0.916 / 0.917 |
| reset during fade | 192 | 0.292 / 3.417 / 3.625 | 0.333 / 3.750 / 4.292 | 0.334 / 1.959 / 3.625 |
| single launch + FIR/A2 | 96 | 2.458 / 4.500 / 4.500 | 2.416 / 5.416 / 5.416 | 2.125 / 6.375 / 6.375 |

Staging alone moved the pre-I1 median from 0.584 to 0.708 µs and pre-dual median from 0.584 to 0.792 µs. The close/trial median fell by 0.042 µs, the A2 hop median rose by 0.041 µs, and the dual closure median stayed at 3.542 µs. The staging-only trace had 147 running-time overruns among 395 wall misses, including 18 pre-emission callbacks. At tick 1802282, close/trial with FIR/A2 ran for 8.292 µs with 0.559 µs allowance. The 7.733 µs lower bound exceeded budget by 2.525 µs. Staging alone did not earn its resource cost as a worst-case remedy. [Staging-only trace](../../../build/stage-09-2/correlated-summary.log) · [Raw classifications](../../../build/stage-09-2/correlated-misses.tsv)

### A2 hop investigation

A diagnostic copy of the staged source timestamped each lane's rolling update, rebase and normalization within the same observed hop. Across 2,453 hops, their **stereo** median wall costs were 334, 250 and 250 ns respectively. At tick 869756 the left lane closed and the right ran trial zero. The kernel recorded 7.667 µs running and zero time interrupted or preempted. The two lane spans totaled 0.416 µs rolling, 0.292 µs rebasing and 0.334 µs normalizing. The 0.600 µs correlation allowance gives 7.067 µs lower bound for that instrumented callback. Individual spans include timestamp cost. At tick 1054781 the rolling bracket itself took 7.208 µs wall, while 6.708 µs of the full callback was interrupted. These observations limit attribution to individual operations. [Per-lane absolute brackets](../../../build/stage-09-2/section/hops.tsv) · [Same-session scheduling](../../../build/stage-09-2/section/correlated-misses.tsv)

The localized A2 change explicitly zero-fills its existing small ring on reset and traverses contiguous ring spans for both warm-up and steady rolling updates. The one-lag rebase walks the same squared differences newest first across the wraps. No extra heap or working array is required. At 192 kHz, w=124, each A1 emission still updates 125 lags per lane, and each due hop recomputes 124 squared differences for the nominated lag before the original normalization. The test compared every difference and normalized word, and each rebase cursor, through warm-up, full rotation, wrap and reset at four rates. The final A2 hop, dual-close and close/trial medians fell by 0.251, 0.375 and 0.375 µs against entry. Reset median increased by 0.042 µs. The timing gate evaluates individual deadlines as well as these distributions. [Final lag update and tests](../../../rust/dsp/src/instrument/i1/capture.rs) · [Matched event logs](../../../build/stage-09-2/after-collisions.log)

### Final scheduler evidence

The separate final diagnostic linked the production qualification DSP rlib and used the registered collision schedule. It retained all **2,483,898** consecutive callback brackets as little-endian (uptime-start, uptime-end) u64 pairs, and retained the detailed context of all **2,040** wall misses. Kernel thread-state intervals covered every missed bracket. The 26 synchronization syscalls bounded trace-to-uptime offset to [184893546743125, 184893546743542] ns. Charging the 417 ns interval and a further 100 ns gave 517 ns uncertainty. Non-running time sufficed in 1,504 cases, 102 fell within uncertainty, and **434** exceeded the deadline even in running time. The independent section-instrumented session above has its own clocks and classifications. [Every callback](../../../build/stage-09-2/final-trace/callbacks.le) · [Markers](../../../build/stage-09-2/final-trace/markers.tsv) · [Final classifications](../../../build/stage-09-2/final-trace/correlated-misses.tsv) · [Actual lane replay](../../../build/stage-09-2/final-trace/lane-context.tsv)

| Absolute tick | Actual operation | Traced running µs | Conservative lower bound µs | Minimum reduction µs |
|---:|---|---:|---:|---:|
| 19601 | Both FIRs and A2 hop, both lanes live, neither lane closing or trying | 5.875 | 5.358 | 0.150 |
| 20561 | Both FIRs and A2 hop with both lanes closing | 7.167 | 6.650 | 1.442 |
| 77849 | Registered dual closure with FIR and A2 | 6.791 | 6.274 | 1.066 |
| 1589573 | Both live lanes close on the hop at age 5759 | 15.791 | 15.274 | 10.066 |
| 1593493 | Pre-dual FIR at age 2278, both live, neither lane closing or trying | 6.458 | 5.941 | 0.733 |
| 1136192 | Left close and right trial zero with FIR/A2 | 7.375 | 6.858 | 1.650 |

All six brackets had zero observed non-running time. The first five ran on performance cores in the kernel records, verified across the uncertainty envelope. Tick 1136192 ran on efficiency core 0. Across the trace measurement interval 94.73% of recorded running time was on performance cores. Successive running segments changed logical core 787 times. These values come from scheduler state and core records, independently of the callback-end samples. The diagnostic includes stalls and trace effects. The short qualification probe uses its own enclosing thread clock and retains unresolved observations. The earlier trace also had one confirmed overrun at a tick immediately preceding a dual emission. The final trace had 25 pre-dual and 23 pre-I1-only running-time overruns. The experiment therefore cannot certify T−1. [Core residency and migrations](../../../build/stage-09-2/final-trace/residency.log) · [Core coverage per miss](../../../build/stage-09-2/final-trace/miss-core-coverage.tsv)

## Production numerical and resource evidence

Five independent 18,500-tick stereo fixtures graded all **185,000 lane samples**. Chronological published and held features, signed wet, P, A4, converted f32 and preceding cache met their exact predicates. The independent full-window wet error peaked at 1.124101e−15 FS. Seven rectangular QR cases passed with maximum moment, fitted coefficient and residual errors of 2.09e−15, 5.44e−15 and 6.15e−15. The four actual electrical paths passed their 24,000-frame comparison. The run retained original M5, actual same-call commit ownership, acquisition expiry, monotone lane serials across reset, exact permission withdrawal, 18 owning-site fault checks and peer progression. The 20,000-tick partition suite included empty and oversized slices, fault at 6100 and reset at 11000. [Joined report](../../../build/stage-09-2/final/i1-production-qualification/run-K8D5hd/children/i1-production-numerics/run-XTnsy6/joined.json) · [Component results](../../../build/stage-09-2/final/i1-production-qualification/run-K8D5hd/children/i1-production-numerics/run-XTnsy6/components.json)

| Prepared stereo measure | Entry bytes | Final bytes |
|---|---:|---:|
| Inline stream, including descriptors and staging | 17,872 | 18,928 |
| Analysis/control peak of 43 rate entries | 61,024 | 62,080 |
| Total prepared peak | 679,968 | 681,024 |
| Requested heap at peak (32 allocations) | 662,096 | 662,096 |
| Darwin usable heap at peak | 670,208 | 670,208 |

Four 256-byte arrays and four 8-byte targets account for all **1,056** added bytes. Incremental padding is zero and stream alignment is 16 bytes. Both peaks occur just below 192 kHz. Analysis/control headroom is 3,456 bytes and total headroom is 157,836 bytes. Darwin usable size exceeds requests by 8,112 bytes. Allocator-private overhead and RSS are unmeasured. The painted-stack baseline was 272 bytes, with 3,376 bytes for the worker processing stereo, a 3,104-byte observed increment. Live allocation/reallocation/free counts were **0/0/0**. With FPCR zero, active tails yielded 2,092,500 nonzero subnormal observations. Idle and passive silence yielded exact zero. The focused active/silent median ratio was **1.01659** (limit 2). [Memory, heap and stack](../../../build/stage-09-2/final/i1-production-qualification/run-K8D5hd/children/i1-production-memory/run-6rQc9z/evidence.json) · [Denormal measurements](../../../build/stage-09-2/final/i1-production-qualification/run-K8D5hd/children/i1-production-denormal/run-50oATI/denormal.json)

## Deterministic miss-context grading

Production publication and public inspection enter the same timing grader. It checks absolute warm-up or stress-cycle position, scheduled block length, callback span and the two-lane domain of all seven mask fields. An independent stream, advanced from tick zero on the registered workload, constructs expected context in a fresh zeroed value. The reader checks every submitted field against the result. Replay observes lane activity, accepted launch/replacement, detection/retirement, reset, due FIR and hop clocks, closure and trial. The same-tick coincidence flags are accumulated within the callback. Passive-bank trial cursors and closures are read per lane. Histograms, weighted means, nearest-rank percentiles, maximum, miss tail and conservative thread attribution retain their existing gates. [Shared replay](../../../tools/validation-rs/src/identity/resources/matrix.rs) · [Record and distribution grader](../../../tools/validation-rs/src/identity/resources/distribution.rs)

For public reinspection the new executable read the Review 9.1 synthetic receipt against its matching historical runtime inputs. Its unmodified reports and both receipt copies passed. Copies of that positive fixture were modified, then the changed artifact digest was recomputed in both current.json and receipt.json before inspection. The unchanged workload, histogram, timing, tick and provenance otherwise matched. The permanent controls also exercise these predicates at the dependent reader used during production qualification. [Copy and rehash script](../../../build/stage-09-2/context-copies.rb) · [Production controls receipt](../../../build/stage-09-2/final/i1-production-qualification/run-K8D5hd/children/i1-production-controls/run-CbAW6w/evidence.json)

| Public schema 3 stress fixture | Expected and observed |
|---|---|
| Unchanged B=1 miss at tick 208 | Accepted, exit 0 |
| Tick 208, active, closed and replacement = 255, reset = true | Rejected, lane-mask domain |
| Original miss moved to tick 209 | Rejected, stress miss block position |
| Tick 208, active = 2 | Rejected, replayed context |
| Tick 208, a1_fir = true | Rejected, replayed context |
| Tick 208, fault = 1 | Rejected, replayed context |

[Valid receipt](../../../build/stage-09-2/control-valid-context-inspect.log) · [Exact counterexample](../../../build/stage-09-2/rehashed-impossible-context-inspect.log) · [Wrong position](../../../build/stage-09-2/control-off-schedule-tick-inspect.log) · [In-range lane](../../../build/stage-09-2/rehashed-wrong-active-inspect.log) · [Wrong FIR](../../../build/stage-09-2/rehashed-wrong-fir-inspect.log) · [Wrong fault](../../../build/stage-09-2/rehashed-wrong-fault-inspect.log)

## Final short gate and sustained dispositions

The final Release runner retained 4,790 raw wall misses in the six-cell probe. Four had sufficient off-thread evidence under the enclosing CPU-clock rule. The remaining **4,786** were unresolved, including 4,784 at B=1. The separate kernel trace explains only its own samples. On the final executable both moving B=17 percentiles cleared their half-block limits, and the short 192 kHz/B=64 mean was 14.756%. Each cell lasted three seconds. The 60-second cell means, sustained percentiles and ten-minute stress result remain unqualified.

| Rate / block / activity | Callbacks | Seconds | p50 / p99 / p99.9 / max µs | Mean stereo CPU | Wall / off-thread / unresolved |
|---|---:|---:|---:|---:|---:|
| 176400 / 17 / moving | 208156 | 3.000002 | 13.083 / 16.625 / 23.333 / 159.875 | 13.679% | 2 / 0 / 2 |
| 192000 / 17 / moving | 210349 | 3.000001 | 12.958 / 17.291 / 26.041 / 118.333 | 14.729% | 3 / 3 / 0 |
| 192000 / 1 / active | 3032422 | 3.000000 | 0.583 / 1.750 / 3.375 / 309.459 | 12.768% | 1767 / 0 / 1767 |
| 192000 / 1 / replacement | 3903451 | 3.000001 | 0.333 / 1.625 / 2.125 / 80.708 | 8.561% | 1279 / 0 / 1279 |
| 192000 / 64 / moving | 56622 | 3.000071 | 48.000 / 61.709 / 132.958 / 303.208 | 14.756% | 0 / 0 / 0 |
| 192000 / 1 / collision | 3603077 | 3.000000 | 0.542 / 1.667 / 2.792 / 350.292 | 9.814% | 1739 / 1 / 1738 |

The fresh entry measured 6,163 raw and 6,055 unresolved misses. Its 176.4/192 kHz moving B=17 p99.9 values were 38.291/32.083 µs, and its 192 kHz/B=64 moving mean was 14.374%. The final short B=64 mean and ordinary active B=1 median increased, even as collision and hop medians improved. Final registered collision coverage included 244 dual closes (four wall misses) and 243 close/trials (zero wall misses). The dual-close maximum was 7.667 µs. The independent audit reconstructed the six distributions, sample counts, ranks, maxima, raw tails and attribution from each run. [Entry audit](../../../build/stage-09-2/baseline-audit.log) · [Final audit and event coverage](../../../build/stage-09-2/final-probe-audit.log) · [Final distributions and raw miss files](../../../build/stage-09-2/final/i1-production-qualification/run-K8D5hd/children/i1-production-probe/run-L7f2aO/probe.json)

All six final cells measured a zero-nanosecond median empty bracket at clock granularity and 250 ns median enclosing instrumentation. No overhead was subtracted. Thread-clock resolution was 42 ns. Performance-core IDs accounted for 99.868% of callback-end observations. An external host snapshot at probe start recorded load averages 3.12/5.33/5.85 and the IDE's C++ indexer at 79.6% CPU. This limits interpretation of comparisons between host intervals. [Probe environment](../../../build/stage-09-2/final/i1-production-qualification/run-K8D5hd/children/i1-production-probe/run-L7f2aO/timing-environment.json) · [Outside-sandbox host snapshot](../../../build/stage-09-2/final-probe-host.log)

**The production parent deferred the 420-cell matrix and ten-minute stress child** after the failed short gate. There is no passing sustained receipt for this implementation. No previous executable's timing is credited to this candidate. [Production inventory](../../../build/stage-09-2/final/i1-production-qualification/run-K8D5hd/inventory.json)

## Complete production invocation and shipping checks

The Python-blocked production parent `run-K8D5hd` ran for 1,234.460 s and returned exit 1 at `i1-production-probe`. The frozen aggregate ran once as its child. Public terminal inspection accepted each passed child and returned exit 1 for the failed probe and parent. Schema 3 issues successful artifact inventories for passed receipts. The failed runs retain their terminal errors, run-local raw observations and matching current/receipt copies. [Parent receipt](../../../build/stage-09-2/final/i1-production-qualification/run-K8D5hd/receipt.json) · [Terminal identity and digest audit](../../../build/stage-09-2/terminal-audit.log)

| Child | Run | Public disposition |
|---|---|---|
| Production memory | `run-6rQc9z` | Passed |
| Production controls | `run-CbAW6w` | Passed |
| Production numerics | `run-XTnsy6` | Passed |
| Production denormal | `run-50oATI` | Passed |
| Production audio | `run-ntKlFq` | Passed, 18 identical WAV members and historical archive identity |
| Production mutants | `run-WLUV6y` | Passed, 14 compiled defects rejected at their nominated behavioral predicates |
| Frozen qualification | `run-jr7w3V` | Passed, 932.038 s, 44 producers, 14 comparisons, 992 terminal artifacts |
| Production probe | `run-L7f2aO` | Failed, unattributed callback deadline misses |
| Production timing / stress | Deferred / deferred | Short-gate prerequisite failed |

Frozen stationary retained 108 passes and nine unsafe rejections (three fundamental, six level/coloration). Motion retained 27 cases, 700 passing cells each at off-depth and actual delivery, with maximum independent full-window wet error 5.551115e−16 FS. The frozen pitch comparison retained the historical classifications across 40,350 rows. Of 105 I1 archive artifacts, 73 matched bitwise, 31 matched measured fields with invocation-local renderer identity, and one retained the approved Stage 08 one-ULP gain disposition. The nine-clip Stage 09 listening archive kept SHA-256 `932f14753446ac3a96bfc089bba8a4eb446f8e3d1676dd9899bb82ca7b81abfc`. Owner listening remains pending. [Frozen comparisons](../../../build/stage-09-2/final/i1-production-qualification/run-K8D5hd/children/qualification/run-jr7w3V/comparisons.json) · [Compiled production controls](../../../build/stage-09-2/final/i1-production-qualification/run-K8D5hd/children/i1-production-mutants/run-WLUV6y/mutations.json) · [Audio identity](../../../build/stage-09-2/final/i1-production-qualification/run-K8D5hd/children/i1-production-audio/run-ntKlFq/evidence.json)

Release native build, CTest 4/4, strict signature and the 20-export inventory passed. The shipping image retained SHA-256 `f0072c08a4e18b9299fdb4623ab20f6140f5bbb81cff3a08ea2bb9db24de262d`. The packaged host measured maximum neutral error 2.98023224e−8 FS, wet error 1.17129312e−38 FS and zero state/partition error. The code revision changes only two private I1 files and three Rust timing-validation files. The shipping route, public ABI, native, physical/electrical, UI, preset, historical Python and offline C++ sources match entry. [Native regression](../../../build/stage-09-2/final/i1-production-qualification/run-K8D5hd/children/qualification/run-jr7w3V/children/native/run-Kw8FYV/evidence.json) · [Packaged regression](../../../build/stage-09-2/final/i1-production-qualification/run-K8D5hd/children/qualification/run-jr7w3V/children/package/run-mT6xPb/evidence.json)

Locked offline debug and Release runs passed 92 DSP tests and 11 validation tests in each profile. The translated x86_64 Release DSP run also passed 92 tests. Both workspaces passed formatting and strict all-target Clippy. The isolated O1 timing check ran separately in Release. Python-blocked packaged recording and preset recall passed all eight WAV comparisons. [DSP Release tests](../../../build/stage-09-2/dsp-tests--release.log) · [DSP debug tests](../../../build/stage-09-2/dsp-tests--debug.log) · [Translated DSP tests](../../../build/stage-09-2/dsp-x86_64.log) · [Validation Release](../../../build/stage-09-2/validation-tests--release.log) · [Validation debug](../../../build/stage-09-2/validation-tests--debug.log) · [Clippy](../../../build/stage-09-2/clippy.log) · [O1 isolated check](../../../build/stage-09-2/o1-isolated.log) · [Packaged recall](../../../build/validation-migration/packaged-audition/run-Ol8feb/comparison.json)

## Decision requested from independent Review 9.2

Accept the corrected public context check independently of the timing decision. **Keep isolated production I1 unqualified at 192 kHz/B=1.** The final candidate improves common hop and closure costs but adds measurable pre-emission work. Both sides of the emission still have confirmed running-time overruns. The final performance-core witnesses alone preclude a zero-miss claim on this host.

The smallest proposed normative decision is to retain the current deadline and withhold promotion of the staging experiment. If the intended qualification target is a reserved performance core, specify the supported hardware and isolation conditions explicitly before a further qualification attempt. Preserve the same absolute wall deadline, conservative running-time attribution and all observations. The c-th sample supplies the final Gram update before factorization, the first trial is due at c+1, and the selected decision at c+18. Distributing those dependencies beyond their due ticks would need an explicit schedule amendment and a new chronological and permission qualification. The measured pre-emission and ordinary overruns also fall outside that dependency chain. This submission proposes no numerical tolerance or sample-deadline change.

## Reproduction

From the repository root at the executable revision, use the local Release native configuration and frozen input checkout. Use a fresh output directory for a new parent. Use the parent's actual run ID when inspecting its children.

```sh
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"
v=tools/validation-rs/target/release/electrobow-validation
profile=build/review-v1/no-python.sb
cargo build --release --locked --offline --manifest-path tools/validation-rs/Cargo.toml
sandbox-exec -f "$profile" cargo test --release --features i1-replay --locked --offline instrument::i1 -- --nocapture
export ELECTROBOW_VALIDATION_OUT=build/stage-09-2/replay
sandbox-exec -f "$profile" "$v" i1-production-qualification build/validation-migration/reference
sandbox-exec -f "$profile" "$v" inspect i1-production-qualification
```

The ignored build tree retains the supplementary diagnostic sources, original and mutated schema 3 receipts, kernel traces, absolute clocks, event histograms and callback brackets. The supplemental SHA-256 manifest covers 188 files, including the failed probe artifacts. [Supplemental manifest](../../../build/stage-09-2/supplemental.sha256) The trace replay uses Instruments System Trace, the trace-start notification, synchronization syscalls and the Rust collision harness. A trace session applies only to its own executable and measured interval. [Final trace driver](../../../build/stage-09-2/final-correlation.rs) · [Recording and export](../../../build/stage-09-2/final-trace/retrace.sh) · [Clock correlation](../../../build/stage-09-2/final-trace/correlate.rb)
