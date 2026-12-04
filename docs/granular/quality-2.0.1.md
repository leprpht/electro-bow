# ElectroBow Granular 2.0.1 audio qualification

## What changed in the output

On the recorded low-E fixture, factory settings put the two granular layers together **1.84 dB below dry**, up from **15.71 dB below dry**. At the top of both Level controls the wet contribution reached **5.79 dB above dry**. Each slot also exceeded dry independently at maximum Level. Dry remained sample-identical with both slots muted. These are measurements of available mix range on specified material.

The reference recording on the development Mac, `~/Desktop/untitled.mp3`, matched the brief on all measured identifiers. It decoded to two channels at 44.1 kHz, with 39.314 s duration, −18.59 dBFS RMS in the first ten seconds, −33.73 dBFS thereafter and a −2.88 dBFS peak. Its mixed audio cannot resolve the contributions of the original guitar and each slot. All comparisons below use controlled inputs.

### Gain budget

The comparison uses one second of recorded FreePats low E at a fixed 0.6 gain, followed by one second of silence. The two synthesized three-second stereo sources contain low, middle and high registers, with different harmonics on each channel. A plays a 44.1 kHz source at a 48 kHz host rate and B plays at unity rate. Both versions use identical samples, performance, seeds and measurement interval. Floats in this table are stereo linear RMS. The WAVs have a common scale. [Fixture credits](../../tools/validation/fixtures/acoustic/ATTRIBUTION.md)

| Stage | 2.0.0 factory | 2.0.1 same physical trims | 2.0.1 factory | 2.0.0 both maximum | 2.0.1 both maximum |
| --- | ---: | ---: | ---: | ---: | ---: |
| Dry guitar | .12370 | .12370 | .12370 | .12370 | .12370 |
| Source A / B | .13416 / .13417 | same | same | same | same |
| Mean performance and slot envelopes | .3415 | .4057 | .4057 | .3415 | .4057 |
| Actual admissions per second per slot | 7.5 | 11.5 | 11.5 | 7.5 | 11.5 |
| Mean active grains per slot | 1.05 | 1.61 | 1.61 | 1.05 | 1.61 |
| A / B raw windowed sum | .06471 / .06582 | .07816 / .08378 | .07816 / .08378 | .06471 / .06582 | .07816 / .08378 |
| Mean window compensation A / B | .788 / .787 | .936 / .937 | .936 / .937 | .788 / .787 | .936 / .937 |
| Fixed wet multiplier | .56 | 1 | 1 | .56 | 1 |
| Linear Level per slot | .65 | .65 | 1 | 1 | 2.5 |
| A / B post-Level | .01426 / .01441 | .04429 / .04766 | .06814 / .07333 | .02193 / .02217 | .17035 / .18332 |
| Mean final wet headroom gain | 1 | 1 | 1 | 1 | .983 |
| Wet after headroom | .02027 | .06505 | .10007 | .03119 | .24090 |
| Hybrid RMS / peak | .12538 / .59554 | .13900 / .62572 | .15808 / .73281 | .12761 / .61211 | .26930 / 1.00000 |

Compensation and performance are time averages. The audio measurements apply each coefficient to its actual frame before accumulating power. Wet is the stereo output minus dry. Its isolated peak can exceed unity when the guitar has opposing polarity. The delivered mix stayed within full scale on the bounded-input tests.

### Where level was lost

- **Decode and playback.** JUCE decodes source PCM directly into resident Rust float planes. There is no file loudness normalization. Rust duplicates mono and preserves stereo. The source-to-host increment sets pitch independently of grain size. Equal-rate reads use the original samples. Other rates use a DC-normalized 32-tap band-limited interpolator. The finite-value guard clamps extreme source frames at ±8. The fixtures peaked at .20910 before windowing. The loader's two-plane pointer lifetime now follows the disjoint-plane access already used by the native decoder.
- **Performance and admission.** The higher absolute guitar channel drives a 22 ms peak follower. Sensitivity sets a .0015–.12 threshold with hysteresis. Attack Response accents rises above a 55 ms baseline. Attack slews the rise and Persistence holds the last detected strength. Previously, a .45 peak reference, a .92 sustained target ceiling, a cadence directly proportional to strength, and an additional launch amplitude term reduced output together. The new reference is .25 peak, maximum Sustain reaches unity, and both cadence and launch amplitude use the square root of the slot intensity. Dynamics still interpolates between level-independent and level-sensitive playing. The global Release envelope tracks performance. On note-off each slot decays from its own prior strength at its own rate.
- **Windows and compensation.** The old gain was `0.56 × Level / (1 + 0.65 × sum(window × tail))`. It attenuated even an isolated full-window grain. A .20 sample, full intensity, zero Texture, factory Level and one grain at its crest yielded .0441 before mixing. The corrected engine yields .20 at factory unity under the same conditions. The old engine used the active windows and never divided by pool capacity. At high overlap its sum-of-windows rule treated contributions as highly correlated, reducing unrelated source reads excessively.
- **New gain strategy.** The window starts and ends at zero with zero slope. Its shoulder broadens with Overlap. Rust sums squared active window weights and uses inverse-root compensation only above unity power. It also compares the actual stereo sum with three times the current source peak. The larger attenuation controls that slot. Attenuation follows increasing load immediately and recovers over 45 ms. This keeps isolated grains at their natural gain, preserves source level differences and bounds correlated buildup without applying a fixed trim. Pure coherent-sum averaging suppressed diffuse material. Pure power compensation alone would allow coincident identical voices to grow with the square root of their count. Peak protection alone would leave the final mixer doing most of the work.
- **Hybrid mix.** Each stereo slot has its own Level ramp. The bus sums A and B, folds stereo wet to mono when required and adds dry at unity. The pre-existing stereo-linked protector reserves headroom for dry and recovers over 35 ms. The bypass crossfade returns to dry over 5 ms. Samples replaced during playback fade from the last wet frame over 16 ms. There is no global makeup gain.
- **Control range.** Factory Level is unity. The physical amplitude range is 0–250%, with square-law knob travel and a +7.96 dB upper limit. In the fixture, unity gave a near-balanced bus while 2.5× provided a dominant layer with limited protector activity. Both slots muted exactly at zero. The editor displays dB. The host retains physical percent units. EBG2 v2 reads v1 physical trims directly. Saved normalized host Level automation will use the new curve.

### Control routing and musical ranges

The React dial constructs its ID from the slot and control, reads the shared TSV range, reverses the JUCE skew for drag, and sends a physical number through the WebView. JUCE resolves the ID and converts to normalized host units once. At the audio block boundary it reads the physical host value, passes the 25-float snapshot through the C ABI, and Rust smooths it on the 1 ms clock. Slots use disjoint eight-value slices starting at indices 9 and 17. Incoming host state goes back to the editor by ID. Browser automation checks gestures, host updates and reset. The embedded editor test writes distinct physical values to all sixteen controls on open and reopen.

The trace found correct slot IDs, descriptor order, FFI units and control consumption. There were two genuine Position defects. Freeze previously ignored manual edits, and the marker showed knob position even when drift, scatter or source boundaries moved the grain. Freeze now holds drift and accepts manual anchor changes. The editor reads the actual center of the newest grain via a per-block atomic snapshot.

The following are five **measured** points at 0, 25, 50, 75 and 100% of normalized knob travel. Tests use eight seconds per point, fixed seeds, opposite-channel sources and live parameter changes. Each adjacent render must differ, the selected structural metric must increase, and the other slot must remain sample-identical below the mix protection threshold.

| Control and metric | A | B |
| --- | --- | --- |
| Grain Size, ms | 12 / 58.2 / 196.5 / 427.1 / 750 | same |
| Density, measured base grains/s | 0.50 / 4.50 / 14.50 / 29.88 / 50.00 | same |
| Position, first source frame as % of file | 0 / 22.33 / 47.33 / 72.33 / 94.67 | same |
| Drift, source excursion as % of file | 0 / 7.68 / 44.53 / 67.50 / 90.00 | 0 / 7.75 / 44.58 / 67.50 / 90.00 |
| Overlap, mean simultaneous grains | 5.12 / 7.68 / 10.23 / 12.80 / 15.35 | 5.12 / 7.68 / 10.24 / 12.79 / 15.35 |
| Texture, standard deviation of starts as % of file | 0 / 3.50 / 7.01 / 10.51 / 14.01 | 0 / 3.51 / 7.03 / 10.54 / 14.06 |
| Slot Release, new grains after note-off | 6 / 10 / 18 / 34 / 66 | same |
| Level, isolated wet RMS | 0 / .01268 / .05071 / .11410 / .20280 | 0 / .01240 / .04960 / .11160 / .19840 |

The 160 ms Position probe fits its whole window inside the three-second source. At 100% it ends at the final source frame. Grain Size still spans 12–750 ms, and Density remains 0.5–50 base events/s. The pool grew from 48 to 120 slots per engine because 750 ms at 50 base events/s with two companions requires about 113 simultaneous grains. Full pools decline arrivals. The dense clock offsets successive intervals around the grid to avoid near-cancellation on stationary pitched material. The long-grain regression checks both the actual duration and a minimum surviving output RMS. Overlap also changes window shape and companion source offsets. Texture changes scatter, timing, amplitude and window shoulder. Drift travels on a separate host-rate-independent clock. Tail affects voices already sounding at note-off, while later admissions carry the slot's declining launch amplitude. Global Release remains scalable by 0.25–4× per slot.

### Freeze and the packaged host

With six seconds of silent input, 320 ms grains, 30 base events/s, 70% Overlap, 60% Texture and unity trims, frozen wet RMS increased from .03442 to .11058. Admissions rose from about 38.8 to 53.3 per second per slot. The five individual seconds after startup measured .104–.116 RMS. Tests change Size, Density, Position, Overlap, Texture and Level while Freeze is running. Additional cases exercise changing sources, state recall, reprepare, exiting Freeze, dry preservation, and the original source frequency at different host rates. All 140 normal/frozen sweep points are in the evidence CSV. A separate drift test compared the captured position after one second at 32, 44.1 and 96 kHz and checked that it held during Freeze. Combination tests exercised sparse 750 ms fragments, dense 12 ms grains and two maximum-Level 750 ms clouds.

The independent JUCE host opens the actual VST3, restores two samples and renders four recorded DI excerpts. These values are left-channel wet RMS from subtracting the identical dry input across the excerpt and one second of tail.

| Recorded DI | 2.0.0 | 2.0.1 |
| --- | ---: | ---: |
| Palm mute | .00946 | .05620 |
| Bends | .01715 | .08509 |
| Vibrato | .01668 | .09508 |
| Low E | .03087 | .13191 |

### Reproduction and deliverables

The starting checkout was clean at `8140eab`. The branch `baseline/granular-before-gain-8140eab` protects it. The existing independent review worktree at `0855849` was left in place. The corrected branch is `fix/granular-gain-and-controls`. No standard macOS user or system VST3 directory existed at the start. Older review bundles were found outside the active source tree. The exact binary used to make the mixed reference recording could not be established.

From the repository root, render and test with the pinned Rust toolchain.

```sh
EB_RENDER_DIR="$PWD/build/granular-quality/after" cargo test --release --locked --lib render_gain_budget -- --ignored --nocapture
cargo test --release --locked --lib both_slots_five_point_live_audio_sweeps -- --nocapture
cargo test --release --locked --test granular_timing -- --ignored --nocapture
ctest --test-dir build/granular-quality/native --output-on-failure
```

Local evidence is under `build/granular-quality/`. The `before/` and `after/` directories contain common-scale float WAVs for dry, A, B, protected wet and mix, plus packaged-host stereo WAVs. The `same-trim` pair holds physical settings constant. The `default` and `maximum` pairs use the respective versions' factory and highest Levels. The `freeze` pair uses identical physical settings and silent guitar. The before-only probe patch can be applied to a detached checkout of the baseline. Independent readback verified identical dry samples and reconstructed every mix from its dry and protected wet stems within 0.000001. The CSVs include RMS, sample peaks, envelope coverage, launch amplitude variation, interval variation and differences between adjacent audio renders. [Stem measurements](measurements-2.0.1/stem-meters.csv) · [Parameter sweeps](measurements-2.0.1/sweeps.csv)

Rust changes are in `rust/dsp/src/granular/{layer,mod,performance,sample,tests,measurements}.rs`, `parameters.tsv`, `rust/dsp/src/ffi/granular.rs` and `rust/dsp/include/electrobow_granular.h`. JUCE integration changed in `Source/PluginProcessor.{cpp,h}`. The frontend changed in `UI/src/App.tsx`, `types.ts`, `components/Knob.tsx` and `UI/tests/instrument.spec.ts`. Native regressions live in `tests/EditorSmokeTests.cpp`, `tests/GranularProcessorTests.cpp` and `tools/validation-rs/native/granular.cpp`. Product, package and lockfile versions identify the corrected release as 2.0.1.

### Release artifacts and real-time results

| Platform | Verification |
| --- | --- |
| macOS, arm64 | Built the universal Release VST3 with pinned Rust and JUCE. All seven CTest targets passed, including host rendering and the native editor. All 16 Chromium/WebKit browser cases passed. The installed bundle passed deep/strict signature verification. Each architecture slice embeds the rebuilt HTML, JavaScript and CSS. |
| macOS, x86-64 | The independent Intel host loaded the installed Intel slice through Rosetta, restored the frozen project and rendered all four DI excerpts. |
| Ubuntu 26.04, x86-64 | Built the Release VST3 in an isolated emulated x86-64 environment. Rust, sample import/state, packaged-host rendering and the native WebKitGTK editor open/reopen checks passed. The Linux archive passed the project's package check. Ardour 9 scanned the VST3, saved and reopened automation and exported 96,000 stereo frames. The silent control measured zero RMS. Frozen output measured .19540 left and .19865 right. |
| Windows, x64 | Built the corrected Rust Release archive for the MSVC target and verified its COFF-x86-64 format. A Windows JUCE/VST3 build and native Windows host run remain outstanding. |

The five-minute stereo-source benchmark runs both slots at 750 ms, 50 base events/s, full Overlap and intensity, with Texture automation. One source is 44.1 kHz and the other is 48 kHz. Numbers are p99 wall time in microseconds on the Apple Silicon development Mac. The production library excludes the test probes. The allocation/deallocation regression passed for render, reset, Freeze queries and replacement.

| Rate | 64 frames, Rust / budget | 512 frames, Rust / budget |
| --- | ---: | ---: |
| 44.1 kHz | 164 / 1,451 | 1,454 / 11,610 |
| 48 kHz | 178 / 1,333 | 1,352 / 10,667 |
| 96 kHz | 246 / 667 | 1,900 / 5,333 |

At 96 kHz / 64 frames, the long-source Rust test recorded a 327 µs maximum. The **installed native VST3 host** on the ordinary test thread measured 558 µs p99 and 1,823 µs maximum at that setting. Under concurrent compilation, a 96 kHz / 512-frame host run reached 6,288 µs p99 against 5,333 µs. The protected baseline also had isolated wall-clock deadline misses. These runs distinguish typical DSP cost from host scheduling outliers but cannot establish the cause of each missed deadline. Physical audio-interface timing and live-guitar listening remain unqualified.

The installed file is `~/Library/Audio/Plug-Ins/VST3/ElectroBow Granular.vst3`. Its binary SHA-256 is `8605ae6083b473266e67f8bdc2f518dddc1e2f6da98a6fde23e317527011ad54`. Local distributable archives are `build/granular-quality/after/ElectroBow-Granular-vst3-macos.zip` and `build/granular-quality/linux/ElectroBow-Granular-vst3-linux.zip`. Neither the measurements nor these builds substitute for a guitarist's evaluation of the playing feel. No subjective listening evaluation was performed.
