# ElectroBow 1.7.0 · Local release-readiness assessment

**Disposition. Ready for independent engineering review and owner audition. Public release is blocked.** The playable candidate passed all seven sustained 44.1/48 kHz cells and the ten-minute mixed stress run. Final 192 kHz/16- and /17-frame measurements retain unresolved deadline misses. The isolated I1 timing gate and formal acoustic and listening requirements also remain open. No exception or release approval is implied.

## Revisions and reproducible artifacts

| Item | Identity |
|---|---|
| Clean entry, feature/bowed-string-engine | `6d31386fec84d5d1099bfec9b9330239a8487e35` |
| A2 support, receipt grading and shared storage | `63d22aff58036cdeb7804e5504de68390424b6f1` |
| First integrated build | `c152a70bdbfda51e1c2c549565220349550f5507` |
| Initial audition and callback tools | `9c5b7eaa9c2dd2c07e6f56bd03eeb3890998693f` |
| Final shipping implementation, package and qualification tools | `eeb8a93d8ce3cf6b3c15ad6ac935e613c79e8c4a` |
| Integrated assessment reader | `5bfcac0f5cb8a2a958ad827900cb56243cf0142e` |
| Universal Mach-O | `5d972e53cd144ec5d2b9acad04fece6af1b60198a01252922c0acfbe6ce39f01` |
| [Installable zip](../../../build/1.7.0/ElectroBow-vst3-macos.zip) | SHA-256 `2819fbeb9d48874327a9a3e56f101486030c74f09de56e984c5634d619db2fe9` |
| [Engineering audition zip](../../../build/1.7.0/ElectroBow-1.7.0-audition.zip) | SHA-256 `5a2d5b5a46edd7b0c95dec140e8069364f825a264288226efb0c22f8e4520fbc` |

The CMake project, Rust DSP crate, UI package and built VST3 metadata identify 1.7.0. Both Cargo lockfiles record the updated DSP crate. The six parameter IDs, ranges, defaults, factory programs, VST3 identity and C exports remain compatible. Existing sessions can sound different through the new physical graph. The changelog describes the musician-facing changes. [Changelog](../../../CHANGELOG.md) · [Implementation and actual control mappings](STAGE_11_12_INTEGRATED_ENGINE.md)

## Qualification completed

- The corrected A2 passed the 6,725-fixture independent numerical suite. It rejected the reproduced aliased stop-band tones while preserving weak in-band controls, the original scored rows, labeled coverage and historical counterexamples. Both coherently rehashed false receipts were rejected. [A2 closure](STAGE_10_1_A2_CLOSURE.md)
- Established contact, ring, guide, O1 and O2 stages retain their historical component evidence. I1 production control and numerical suites passed on the integrated source, including independent full-window and QR comparisons. Source-identity discrimination on controlled recorded pairs still requires formal evidence. [Numerics](../../../build/1.7.0/candidate/i1-production-numerics/run-gHCrl9/receipt.json) · [Controls](../../../build/1.7.0/candidate/i1-production-controls/run-aXxKpO/receipt.json)
- Integrated DI tests measured delivered output on 17 musically labeled or adversarial cases. Bends, slide and vibrato followed within one epoch. The real recorded Low E includes its original lead-in. A focused regression also checks the natural hold through disposal. The 25-rate prepared memory survey passed, with worst stereo analysis/control of 62,160 bytes and full payload of 681,104 bytes. Live heap counters were zero. [Integrated tests](STAGE_11_12_INTEGRATED_ENGINE.md)
- Release CTest passed all four targets, including buffer boundaries, lifecycle, bypass, state and editor coverage. The freshly extracted VST3 passed strictness-10 pluginval on arm64 and translated x86_64. Both slices are present, the local ad-hoc signature verifies, and the expected C instrument exports and VST3 factory are present. Physical Intel, Windows, Linux and interactive DAW sessions were outside the measured platform coverage. [CTest](../../../build/1.7.0/retest.log) · [arm64](../../../build/1.7.0/candidate-pluginval-arm64.log) · [x86_64](../../../build/1.7.0/candidate-pluginval-x86_64.log)
- Eight licensed input/output pairs rendered from the extracted VST3 agreed sample-for-sample with the embedded ABI at block 127. The G3 state reload across block sizes 17 and 1,024 reproduced the same output. The bundle also contains a comparison rendered with the archived 1.6.0 VST3. The owner can assess the effect of limiting on the two FreePats Low E examples, both of which reached .98 FS. The remaining examples preserve the same gain convention. [Audition manifest](../../../build/1.7.0/candidate/integrated-audition/run-Z0nmMA/manifest.json) · [Attribution](../../../build/1.7.0/candidate/integrated-audition/run-Z0nmMA/ATTRIBUTION.md)

- A 110 Hz natural decay retained physical output for exactly 750 ms after the last source support and released over 100 ms. All 75 live stationary rows passed the applicable pitch, level, residual and harmonic predicates. The upper-note rate spread passed at each depth. Numerical fault tests checked the cached sample fade and unaffected peer at 32, 44.1, 44.15, 48 and 192 kHz. [Live acoustic measurements](../../../build/1.7.0/candidate/integrated-acoustic/run-CHGF7n/evidence.json)
- The extracted VST3 and both in-place and separate-buffer ABI calls passed neutral reconstruction in mono and stereo at 13 rates from 1 to 384 kHz. At the six tested fallback rates, the non-neutral VST3 output exactly matched the prior 1.6.0 image. Six independent control combinations confirmed finite protected output and silent tails. Two full-Out physical settings reached .98 FS. The largest absolute measured mean of a left-channel sustain window was .00213 FS. [Packaged boundary results](../../../build/1.7.0/candidate/integrated-package/run-Cgi30u/evidence.json)
- Both Rust workspaces passed formatting, strict all-target Clippy and Release tests. The public-receipt controls also passed against the final A2 result at its actual revision. [Rust tests](../../../build/1.7.0/candidate-tests.log) · [Lint](../../../build/1.7.0/candidate-lint.log) · [A2 receipt controls](../../../build/1.7.0/candidate-negatives.log)

The final aggregate inspected nine authenticated receipts, checked the common source revision and executable, and joined both packaged hosts to the extracted image. Eight suites passed. The fixed-block performance suite failed. The independent left/right 110/196 Hz test delivered 109.987/195.918 Hz. Silent, duplicate and inverted lanes had exact symmetry. Moving a control step by one sample changed the delivered signal by at most .000692 FS. Across the eight auditions, metered replay matched every stored output sample. The two Low E pre-protection peaks were 1.04290 and 1.02575 FS, producing maximum gain reductions of .540 and .396 dB. The other six recordings required zero reduction. The public aggregate returns nonzero for the measured failure. [Combined assessment](../../../build/1.7.0/integrated-assessment.json) · [Reader](../../../tools/validation-rs/src/integrated/review.rs)

## Packaged callback timing

A Release JUCE host loaded the universal bundle on an Apple M2 Pro, macOS 26.5.1 (25F80). The staged and extracted executable hashes match. Measurements bracket complete callbacks under user-interactive QoS on OS-scheduled cores. The six-second workload cycles through steady, moving, replacement, mute, idle and subnormal inputs. These are sustained throughput runs, without hardware audio-device pacing. The raw evidence includes actual partition sizes, elapsed duration, sample counts, percentile distributions, measurement bracket observations, and individual miss wall/thread clocks. A late callback contributes to the raw miss count even when enclosing thread time leaves supported scheduler slack.

| Rate / frames | Duration (s) | Mean load | p50 / p99 / p99.9 (µs) | Maximum (ms) | Raw / unresolved misses |
|---|---:|---:|---:|---:|---:|
| 44,100 / 64 | 60 | 2.94% | 50.8 / 74.0 / 86.7 | 0.948 | 0 / 0 |
| 44,100 / 128 | 60 | 2.93% | 106.2 / 136.8 / 152.3 | 0.501 | 0 / 0 |
| 44,100 / 256 | 60 | 2.93% | 216.5 / 262.0 / 289.8 | 0.696 | 0 / 0 |
| 48,000 / 32 | 60 | 3.11% | 25.1 / 37.6 / 48.9 | 0.371 | 0 / 0 |
| 48,000 / 64 | 60 | 3.12% | 50.3 / 70.3 / 109.1 | 6.318 | 29 / 0 |
| 48,000 / 128 | 60 | 3.10% | 103.9 / 131.2 / 151.4 | 1.110 | 0 / 0 |
| 48,000 / 256 | 60 | 3.08% | 213.2 / 247.7 / 275.7 | 1.211 | 0 / 0 |
| 96,000 / 64 | 3 | 6.06% | 49.9 / 69.5 / 165.5 | 1.418 | 1 / 0 |
| 96,000 / 128 | 3 | 6.02% | 100.0 / 126.7 / 287.8 | 0.431 | 0 / 0 |
| 176,400 / 17 | 3 | 10.99% | 13.3 / 20.3 / 30.7 | 0.114 | 2 / 0 |
| 192,000 / 1 | 1 | 20.19% | 1.0 / 2.1 / 7.9 | 0.045 | 1087 / 1087 |
| 192,000 / 16 | 3 | 11.91% | 12.4 / 19.1 / 38.3 | 0.271 | 33 / 1 |
| 192,000 / 17 | 3 | 11.90% | 13.2 / 20.4 / 42.2 | 0.344 | 33 / 3 |
| 192,000 / 64 | 3 | 11.86% | 49.5 / 65.4 / 155.5 | 0.486 | 2 / 0 |
| 192,000 / 128 | 3 | 11.79% | 99.1 / 123.8 / 266.9 | 0.926 | 1 / 0 |

7 of the seven minute-long practical cells passed the applicable mean, p99.9 and deadline predicates. These runs recorded 29 raw misses and 0 unresolved misses. The 96/192 kHz, 64/128-frame checks used short diagnostic durations. The 192 kHz/1-frame result is diagnostic under the approved B≥16 policy. The following measured mandatory configurations missed their gate: 192,000 Hz / 16 (1 unresolved), 192,000 Hz / 17 (3 unresolved). [All final cells, histograms and attribution records](../../../build/1.7.0/candidate/integrated-performance/run-Beg5nn/)

The mixed stress session processed 939,889,730 frames over 600.004 elapsed seconds with 1,506 transport resets. The host scanned every delivered sample, observed a maximum of 0.731185 FS, and completed all five actual partitions. Its declared VST3 maximum was 8,193 frames. The capped DSP preparation processed the final frame of the largest callback in a second chunk. The functional run completed. Its timing receipt was **passed**. [Measured stress and partition events](../../../build/1.7.0/candidate/integrated-stress/run-AoVsz4/)

| Rate / frames | Duration (s) | Mean load | p50 / p99 / p99.9 (µs) | Maximum (ms) | Raw / unresolved misses |
|---|---:|---:|---:|---:|---:|
| 48,000 / 1 | 600 | 4.25% | 1.0 / 1.3 / 1.7 | 0.018 | 0 / 0 |
| 48,000 / 17 | 600 | 3.25% | 13.7 / 22.0 / 26.6 | 0.218 | 0 / 0 |
| 48,000 / 64 | 600 | 2.97% | 50.8 / 62.2 / 70.8 | 0.325 | 0 / 0 |
| 48,000 / 127 | 600 | 3.05% | 100.8 / 122.5 / 134.6 | 0.406 | 0 / 0 |
| 48,000 / 8193 | 600 | 3.05% | 6682.7 / 7277.4 / 7523.8 | 11.713 | 0 / 0 |

The first integrated package had seven passing practical runs and one unresolved miss in each of the three short high-rate boundary cells. Its first mixed attempt crashed at transport reset after the test host submitted 8,193 frames against a declared VST3 maximum of 64. The corrected host prepares the true maximum. A two-second smoke test completed three resets. Both the original measurements and the failed attempt remain archived. [First timing](../../../build/1.7.0/qualification/integrated-performance/run-Zegvye/) · [Invalid host attempt](../../../build/1.7.0/qualification/integrated-stress/run-ZE7Pa5/receipt.json)

## Preserved corrective runs

The entry A2 alias, the first controller's strong-note octave errors and the failed natural hold each have a reproducible witness. The V14 repair changes the active repick condition only. The intermediate pitch-final invocation lacked `rustc` on its child process path and stopped before its licensed replay; the pinned toolchain execution repeated the complete suite. Earlier results remain in the ignored build directories. [Entry alias](../../../build/stage-10-1/entry-tones.csv) · [Initial delivered octave errors](../../../build/stage-11-12/validation/integrated-engine/run-gW8A8i/musical.json) · [False repick](../../../build/1.7.0/final/integrated-acoustic/run-vzWb0k/hold.json) · [Final pitch qualification](../../../build/1.7.0/candidate/pitch-final/run-mNbdGy/receipt.json)

## Outstanding release decisions

- The fixed-block boundary runs at 192 kHz/16 and /17 recorded one and three unresolved late callbacks, respectively. Their mean loads and percentiles met the numerical budgets. The measured enclosing thread times preclude assigning these four events solely to the scheduler. Their audible effect requires a host audition. A focused event trace at those two boundaries can distinguish a DSP peak from host-side work. The existing B≥16 deadline policy requires closure or an explicit owner exception.
- The staged isolated I1 contract still requires its short timing gate, 421 sustained cells, continuous isolated stress and a passing production parent. The owner previously authorized experimental integration with these requirements outstanding. The integrated timing result has separate scope.
- The exercise covers stationary final-wet V17 rows, a seven-rate high-note V20 spread, known component-level sweeps and focused delivered motion cases. A complete integrated formal acceptance matrix, including remaining sweep/spectral reports and a controlled, separately recorded source-recognition study, is outstanding. Weak or mixed input can yield little or no held identity. Movement and saturation need playing and listening at comparable levels.
- The baseline A3 launch is a provisional musical choice. A separate speed/pressure onset gesture produced measured octave errors. The present implementation keeps the qualified physical operating point and uses the measured energy rise. The owner should assess onset texture and whether existing factory presets suit the new engine.
- Owner listening, interactive DAW use and support claims beyond this Mac require independent evidence. Any proposed release before an outstanding normative gate is satisfied requires an explicit owner decision following review.

## Installation and owner audition

1. Close the host and retain a copy of any installed ElectroBow bundle and comparison session. Extract the installable zip and copy the entire `ElectroBow.vst3` bundle into `~/Library/Audio/Plug-Ins/VST3/`. Rescan in a local macOS VST3 host. This engineering build is ad-hoc signed.
2. At 44.1 or 48 kHz and 128 frames, insert ElectroBow on a mono DI track. Start with Out at its unity midpoint and Attack at 50 ms. Play soft and strong Low E and G3. Increase Character from zero to full and compare acquisition, polarity, sustain and loudness at the same monitor setting.
3. Hold a note through vibrato and a slide, repick the same note, change legato, mute, then play again. Compare a short and long Attack. Check for a late start, octave jump, discontinuity, or lingering note. Compare hard bypass and recalled settings. A close interval may yield a single intermediate pitch.
4. Compare the G3 DI, integrated and 1.6.0 files from the audition zip. Then compare the two Low E attacks, bend, vibrato and mute at fixed playback gain. The upper example is a 4× playback-rate derivative, and the repeated phrase edits three recorded attacks. Judge the transition into bow, pressure character, source identity and limiter behavior. No human listening result is recorded here.

The owner decides whether the measured sound and existing presets are musically acceptable, whether controlled listening and the remaining formal gates must complete before release, and whether to request a focused correction. Until independent review and explicit owner authority, this remains a local engineering candidate.
