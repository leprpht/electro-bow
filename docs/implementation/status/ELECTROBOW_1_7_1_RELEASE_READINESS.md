# ElectroBow Direct 1.7.1 — engineering and audition report

**Ready for musical evaluation on macOS.** The universal Release VST3 transforms the incoming guitar at every prepared rate. The native host delivered the constituent pitches at full Character, and recorded bends and vibrato spent longer above the measurement floor. Human listening approval and the 192 kHz small-buffer deadline sign-off remain open. [Installable ZIP](../../../build/1.7.1/ElectroBow-vst3-macos.zip) · [Level-matched listening sampler](../../../build/1.7.1/ElectroBow-1.7.1-audition.zip) · [Raw audio, plots and measurements](../../../build/1.7.1/listening/)

## Baseline and compatibility

Entry was clean on `main` at `901673c93bfb0688d579323023eda82bd6917f7e`. A separate detached checkout under `build/1.7.1/baseline/source` preserves the 1.7.0 sources and rebuilt native Release bundle. The baseline Rust run passed 88 unit and three integration tests, with one optional timing test ignored. All four baseline Release CTest targets passed. The old Rust graph prepared a pitch selector, voice controllers, two traveling-wave strings and I1 capture histories at 32–192 kHz. Outside that interval it used a modal body. Its fallback chord-linearity test therefore said little about ordinary 48 kHz playback. The previous repeatability research found that transferring a guitar's identity to a generated carrier could remove or reverse spectral differences between recorded sources. [Baseline test log](../../../build/1.7.1/baseline/test.log) · [Baseline CTest](../../../build/1.7.1/baseline/ctest.log) · [Source repeatability research](../../research/I1_SOURCE_REPEATABILITY_EVIDENCE.md)

MIDI-free describes the interface. In 1.7.0 audio-derived pitch could still control a virtual string. In 1.7.1 every audible pitched sample comes from the input or its short-lived filter histories. Stereo channels have independent analysis, sustain and resonator states. A coefficient for friction texture and the final peak protector are shared. There is no note acquisition or replacement stage in the production constructor or render loop. The CMake production Cargo command builds with default features. Enabling `i1-replay` adds an offline renderer and leaves the C entry point routed to Direct. [Stream owner](../../../rust/dsp/src/instrument/mod.rs) · [C entry point](../../../rust/dsp/src/ffi/instrument.rs) · [Build configuration](../../../cmake/RustDsp.cmake)

The C ABI, parameter order, ranges, defaults, VST3 class IDs, manufacturer, meter, automatable controls, v1–v5 state readers, UI bridge and 5 ms host bypass ramp are preserved. Attack defaults to 50 ms, the other five dials to 0.5. Loading an old project recalls its surviving settings and plays through the new engine. The JUCE MIDI callback argument is ignored and the legacy pitch telemetry remains idle. The plugin reports zero samples of latency. At conventional rates the tail allowance is now 300 ms, down from 1.25 s. At low rates the bound is the larger of 300 ms and 1,200 frames. Sustain gain can act only while some input or filter history remains. [JUCE integration](../../../Source/PluginProcessor.cpp) · [Integration and migration tests](../../../tests/FilterBankTests.cpp)

## Shipping signal path and tuning

```text
DI → sanitize, input meter → complementary 200 / 800 / 3000 Hz crossover
                                  │
                        original band amplitudes
                                  │
                     four independent band swells
                                  ├─────────────── shaped direct sum ───┐
                                  ↓                                    │
              band-local decay makeup from pre-swell levels            │
                                  ↓                                    │
               low-band rounding + string-driven friction              │
                                  ↓                                    │
                 brightness-dependent tilt and two modes               │
                                  ↓                                    ↓
                            wet sum ──────────── Bow Character blend
                                                             ↓
                                          Out → linked protection → audio
```

| Stage | Implementation and reason |
| --- | --- |
| Input and crossover | Replace nonfinite input with zero and cap finite input at ±16 FS. Three parallel first-order filters yield four amplitude-complementary bands. Their unprocessed sum reconstructs the current sample. The existing crossover scales its cutoffs together near Nyquist. The input meter uses the existing 35 ms release. |
| Attack | Each band and channel tracks a peak with an 18 ms decay and smooths amplitude over 5 ms. A second envelope follows at the dial's nominal 90% rise time, weighted by 0.85, 0.95, 1.10 and 1.25 from bass to treble. Its ratio to the fast envelope, with the original 1.10 opening factor, shapes the band. Zero milliseconds passes the pick. The upper bands swell more gradually without resetting a ringing bass string. |
| Sustain | A 120 ms crest follower measures recent band amplitude. A 900 ms reference holds decaying energy. The ratio begins lifting above 1.20, with up to 5× total gain (14 dB). A smooth confidence curve opens between 0.0004 and 0.0034 FS per band. Makeup rises over 35 ms and withdraws over 12 ms. A cap of six times the fast peak pulls the reference down on mutes. Instantaneous crest headroom protects repicks. All detectors see pre-swell amplitude. |
| Saturation | In the bottom two bands the rounded signal is `x / sqrt(1 + (4x)²)`. Saturation blends in up to 38% of that curve. The symmetric transfer limits crest rounding, avoids asymmetric DC generation and leaves the high bands linear in this stage. This is a perceptual friction approximation. |
| Noise | Emphasize the actual top-band residual and 28% of the upper mids. Smoothed low-mid activity varies its weight from 0.12 to 0.44. A weaker contact term multiplies the actual low-band sum by 0.045 and the difference of two noise smoothers at 1250/4300 Hz. One deterministic xorshift coefficient per frame preserves dual-mono and inverted stereo. Noise scales both terms and disables them at zero. |
| Spectral Movement and body | The ratio of the two upper envelopes to all four envelopes plus a 0.0005 FS regularizer drives tilt and return depth. Two fixed unity-peak bandpasses at 440 Hz (Q 0.85) and 1450 Hz (Q 1.10) take their respective mid-band inputs. Return weights are 0.08–0.33 and 0.04–0.22. The cutoffs scale together at low rates. No moving filter poles, sweep oscillator or delay-line feedback is needed. |
| Character and Out | Character interpolates between the shaped direct sum and the complete wet sum. The wet histories advance even at zero depth. Attack and four depth targets smooth over 12 ms and initialize at the first requested settings. Out retains its linear 0–2× trim, unity midpoint, 10 ms full-range slew, linked 0.98 FS sample-peak ceiling and 50 ms recovery. |

**File map.** The new effect lives in `effect/mod.rs`, `effect/envelope.rs` and `effect/texture.rs`. The original modal body's bandpass is shared via `mode.rs`. `filter_bank/mod.rs` and `output/mod.rs` supply the crossover and output protection. The original filter-bank C API and its Attack, Character, Expression, Resonance and Texture stages retain their previous behavior for independent callers. `instrument/legacy.rs` owns the archived physical/fallback renderer and its tests. A2, voice, ring, friction, waveguide, O2 and I1 remain gated to tests or offline replay. The validation workspace still drives the historical stream through `i1_replay::integrated_replay`. Build metadata, both Cargo locks, UI package metadata, help text, README and changelog identify the new version or behavior. [Direct processing](../../../rust/dsp/src/effect/mod.rs) · [Amplitude analysis](../../../rust/dsp/src/effect/envelope.rs) · [Texture](../../../rust/dsp/src/effect/texture.rs) · [Shared mode](../../../rust/dsp/src/mode.rs) · [Replay implementation](../../../rust/dsp/src/instrument/legacy.rs)

## Musical and numerical evidence

Tests exercise the shipping C route with a close dyad, fifths, octaves, major and minor triads, an open voicing, alternate tuning, unequal string levels and tones at crossover frequencies. The full-depth spectral tests cover 22.05, 44.1, 48, 88.2, 96, 176.4 and 192 kHz. A known-tone Hann projection must retain 0.55–1.6 times each original fundamental amplitude. This allows intended coloration while rejecting a lost string or major gain imbalance. A projection at half the lowest tone must stay below 0.008 FS on these inputs. At 48 kHz a separate test projects onto the known phase curves of two independently moving strings, including a bend and a component mute. Measured component gain changes were −0.17 to +0.43 dB, inside the ±3 dB guard. [Production ABI tests](../../../rust/dsp/tests/direct_effect.rs) · [Package measurements](../../../build/1.7.1/listening/measurements.json)

The packaged neutral test covered 12 sample rates from 1 to 384 kHz in both mono and stereo. Maximum reconstruction error was 1.49 × 10⁻⁸ FS against a 10⁻⁷ FS tolerance. Full-depth output at block sizes 16 and 1024 matched exactly on these inputs. A silent stereo peer stayed exactly silent. Rust tests additionally cover opposite polarity, exact silence from reset, deterministic reset, depth interpolation, within-band transients, control steps displaced by one sample, every control corner, faults, overrange input and recovery. CTest compares individual crossover samples against the frozen C++ reference. [Packaged boundary rows](../../../build/1.7.1/listening/measurements.json) · [Release CTest](../../../build/1.7.1/ctest.log)

**Sustain.** The table shows the end of the last 20 ms window above −40 dBFS RMS at original recording gain. Use it as a within-take comparison. For phrases, it measures the last above-threshold activity, which can include several gestures. A truncated recording limits the measurable extension.

| Stimulus | DI | Full Direct | Extension |
| --- | ---: | ---: | ---: |
| Synthetic 110 Hz decay, exponential rate 3.2/s | 0.90 s | 1.34 s | 440 ms |
| Synthetic open E / power chord | 0.68 / 0.76 s | 1.04 / 1.14 s | 360 / 380 ms |
| Synthetic overlapping arpeggio | 1.16 s | 1.50 s | 340 ms |
| Guitar-TECHS P1 passage 60 / 204 | 0.38 / 0.76 s | 0.60 / 1.00 s | 220 / 240 ms |
| Guitar-TECHS bend / vibrato / palm mute | 0.88 / 0.70 / 0.26 s | 1.56 / 1.06 / 0.44 s | 680 / 360 / 180 ms |
| Q slide G | 2.12 s | 2.78 s | 660 ms |
| FreePats soft / strong Low E, one-second excerpts | 1.00 / 1.00 s | 1.00 / 1.00 s | Both still above threshold at the cut |

At low level, a stationary 50 Hz hum plus seeded noise changed by −0.65 dB. The decaying-note regression requires >2× amplitude in its 700–800 ms interval, less than 15% excess makeup after settling into pickup noise, and a 3–5.5× wet level difference for a 4× input change. In the first 8 ms its shaped RMS must stay between 2% and 55% of dry. These are engineering guards for these particular levels and windows. A single absolute floor cannot distinguish every noisy pickup from a quiet string. [Decay envelopes and spectrogram](../../../build/1.7.1/listening/synthetic-calibrated-decay/analysis.png) · [Open-chord comparison](../../../build/1.7.1/listening/synthetic-open-E/analysis.png)

**Color and source distinction.** At maximum Saturation, a 200 Hz input at 0.05, 0.25 and 0.60 FS produced third harmonics of −65.9, −41.1 and −34.4 dBc. Fundamental changes were −0.07, −0.43 and −1.28 dB. The measured stationary means were zero. Before final qualification the target limits were −3 to +2 dB fundamental gain, DC below 0.0001 FS, third-order/difference products below −28 dBc for the 187/233 Hz pair at 0.18 FS per tone, and the two selected odd foldbacks below −65 dBc for a 9.7 kHz input at 0.45 FS. These bounds retain the fundamental, limit spurious low components to about 4% amplitude, and demand much lower high-frequency foldback. The first sustain detector modulated ordinary beating and missed the IM limit at −25.2 dBc. The 120 ms follower and 1.20 knee brought the strongest measured product to −34.8 dBc. The maximum measured foldback was −85.1 dBc. These are targeted measurements, without a general alias-free or perceptual-transparency claim. [Diagnostic stimuli and thresholds](../../../tools/validation/direct_audition.py)

At original gain, the FreePats strong-minus-soft contrast in upper/lower spectral power was 19.92 dB on DI, 0.35 dB on 1.7.0 and 19.69 dB on Direct. On Guitar-TECHS P1-minus-P2 passage 132 it was 13.63, 0.53 and 12.02 dB respectively. The metric uses Welch power over 800–6000 Hz relative to 70–800 Hz during 270–550 ms. It is invariant to overall level. The FreePats pair differs in attack layer. Guitar, player and pickup differ together between the TECHS takes. These recordings support a claim about spectral distinction on these examples. Controlled pickup recognition and subjective guitar identity remain unverified. At full Character and unity Out, the 23 measured inputs reached at most 0.847 FS before protection and had 0 dB measured maximum reduction. A second render at quarter trim, restored by 4× offline, provided the pre-protection comparison. [Fixture credits](../../../tools/validation/fixtures/acoustic/ATTRIBUTION.md) · [Per-take results](../../../build/1.7.1/listening/measurements.json)

## Audition material

The local collection contains 23 DI cases and four separate real bowed references. It includes licensed soft and strong Low E, bends, vibrato, muting, edited repicks, a playback-rate derivative, Q legato, a natural harmonic, a slide, a layered D chord made from actual string recordings, and four explicitly synthetic controls. Each DI folder contains raw float WAVs and level-matched copies of DI, Attack alone, both plugin versions at full Character, and the 1.7.1 factory setting. Each render uses native sample rate, original input gain, 127-frame calls, and 1.3 s of appended silence. Matching uses a single gain per whole file and a common target with peak headroom within the comparison. The raw WAVs preserve performance-level differences. The matched copies are for tone and articulation comparisons. The Vaisvil bow recordings are independent performances. The Q derivatives are local regression material with undocumented individual recording credits. The portable sampler contains licensed excerpts and synthetic material. Frozen fixtures and hashes were left intact. [Sampler](../../../build/1.7.1/ElectroBow-1.7.1-audition.zip) · [Full listening directory](../../../build/1.7.1/listening/) · [Recorded layered chord](../../../build/1.7.1/listening/Q-layered-D/1.7.1-matched.wav)

## Real-time performance and storage

Apple M2 Pro, macOS 26.5.1 (25F80), Apple Clang 17.0.0, Rust 1.100.0, JUCE 9.0.2 and CMake 4.4.3. A native Release JUCE host loaded the extracted universal package. Each fixed cell warmed up over one second of audio and then ran unpaced for two wall seconds with user-interactive QoS. The six-second input cycle contains two pitches, a moving component, decay and mute. Wall time brackets the complete plugin callback. Input preparation, clock calibration, output scanning and record writes happen outside the bracket. Load divides total bracket time by total available callback time. The 56 cells cover 44.1/48/96/192 kHz, both channel layouts, and 16/17/32/64/128/256/512 frames. [All 56 measured callback distributions](ELECTROBOW_1_7_1_CALLBACK_TIMING.csv) · [Benchmark driver](../../../tools/validation/direct_timing.py) · [Native measurement bracket](../../../tools/validation-rs/native/measure.h)

| Stereo rate / frames | Mean µs | Median µs | p99 µs | p99.9 µs | Maximum µs | Raw misses |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 44.1 kHz / 64 | 6.13 | 5.92 | 13.08 | 22.58 | 384.00 | 0 |
| 48 kHz / 64 | 6.04 | 5.92 | 9.92 | 18.54 | 131.33 | 0 |
| 96 kHz / 64 | 5.97 | 5.92 | 9.79 | 17.67 | 81.63 | 0 |
| 192 kHz / 64 | 5.92 | 5.79 | 9.33 | 18.38 | 83.46 | 0 |
| 192 kHz / 16 | 1.61 | 1.58 | 2.08 | 9.13 | 43.75 | 0 |
| 192 kHz / 17 | 1.70 | 1.67 | 2.21 | 9.04 | 36.92 | 0 |

The fixed matrix recorded 10 raw misses in 32,949,919 callbacks. All ten had measured enclosing thread time below the deadline. The highest cell mean load was 1.94%. On the rebuilt 1.7.0 baseline the same stereo workloads averaged 55.96 µs at 48 kHz/64 and 12.55 / 14.00 µs at 192 kHz/16 and /17. A 60-second mixed-partition run processed 603,944,162 stereo frames and 967 resets with a peak of 0.211 FS. It recorded two raw wall-clock misses, both with thread time below deadline. This covers roughly 3.5 hours of 48 kHz audio dispatched offline. [Baseline timing](../../../build/1.7.1/baseline/timing.csv) · [Mixed stress](../../../build/1.7.1/stress.csv)

**High-rate deadline remains open.** Twelve-second stereo repeats recorded nine wall misses at 192 kHz/16 and eleven at /17. One /16 event also exceeded the deadline in enclosing thread time. A further /16 trace recorded three misses over 6,337,775 callbacks, at different positions in the input cycle. Their wall times were 88.8–111.0 µs and their thread times were 48.3–64.8 µs against an 83.3 µs deadline. The original long-run thread overrun is unexplained. A fast median and a subsequent clean CPU-time trace cannot rule it out. Hardware-paced DAW scheduling remains unmeasured. [Focused /16](../../../build/1.7.1/focus-16.csv) · [Focused /17](../../../build/1.7.1/focus-17.csv) · [Individual follow-up misses](../../../build/1.7.1/trace-16.misses.csv)

The prepared production Rust payload measured 1,024 fixed bytes plus eight float buffers of the requested capacity, in both mono and stereo. At 16/64/512/8192 frames this is 1,536 / 3,072 / 17,408 / 263,168 bytes. JUCE also prepares one bypass scratch float per active channel per frame, up to 65,536 bytes at stereo/8192. Figures exclude allocator padding, framework overhead and executable pages. At stereo/8192 the historical replay measured 530,368 requested Rust bytes at 48 kHz and 613,920 at 192 kHz. The allocator counter recorded zero alloc/realloc/free operations during 1,000 shipping stereo ABI callbacks and reset. The effect uses fixed-bound loops, prepared coefficients and no audio-thread I/O or locks. [Storage probe](../../../build/1.7.1/storage.log) · [Allocator regression](../../../rust/dsp/src/ffi/tests.rs)

## Build, tests and reproducibility

The Release zip SHA-256 is `32b58690d4f032c106b03107ab3e6cb774d9189447735c4f8c1df31a76b63068`. The staged and extracted executables both hash to `f8d3254610254c2c9942345df3d06b171603e84e2035e44ce0ff3f82fc672491`. Both architectures are present. The existing ad-hoc signature verifies after extraction. The native host exercised the extracted VST3 itself, including zero reported latency, parameter discovery and state recall. A translated x86_64 JUCE host delivered bit-identical stereo samples to the native host on the recorded layered D chord at 17 and 127 frames. Physical Intel hardware, Windows, Linux and an interactive DAW were outside this run. [Release build](../../../build/1.7.1/final-build.log) · [Intel-slice comparison](../../../build/1.7.1/translated-intel.json)

Commands below were executed from the repository root unless a directory is specified. The local Rust bin directory was added to PATH.

```sh
cargo test --locked --offline
cargo fmt --all -- --check
cargo clippy --all-targets --locked --offline -- -D warnings
cargo clippy --all-targets --features i1-replay --locked --offline -- -D warnings
cargo test --release --locked --offline --features i1-replay
cargo test --release --locked --offline direct_tests -- --nocapture
cargo test --release --locked --offline --lib isolated_read_cost -- --ignored --nocapture
cargo fmt --manifest-path tools/validation-rs/Cargo.toml --all -- --check
cargo clippy --all-targets --locked --offline --manifest-path tools/validation-rs/Cargo.toml -- -D warnings
cargo test --release --locked --offline --manifest-path tools/validation-rs/Cargo.toml
cargo test --release --locked --offline --manifest-path tools/validation-rs/Cargo.toml --test packaged_recordings -- --ignored --nocapture
export ELECTROBOW_VALIDATION_OUT="$PWD/build/1.7.1/historical"
cargo run --release --locked --offline --manifest-path tools/validation-rs/Cargo.toml -- integrated-engine
cargo run --release --locked --offline --manifest-path tools/validation-rs/Cargo.toml -- integrated-acoustic
python3 build.py --cmake-arg 'CMAKE_OSX_ARCHITECTURES=arm64;x86_64'
python3 run_tests.py
(cd UI && npm run format:check && npm test)
codesign --verify --deep --strict build/1.7.1/extracted/ElectroBow.vst3
lipo -archs build/1.7.1/extracted/ElectroBow.vst3/Contents/MacOS/ElectroBow
```

Default and replay DSP runs each passed 90 unit tests, four dedicated Direct integration tests and three other ABI tests. The manual historical timing test also passed separately. All four Release CTest targets passed, including editor and processor integration. The UI passed formatting and 22 Chromium/WebKit cases. The separate validation workspace passed its 11 default tests. Its opt-in packaged recording test also passed all four prior audition presets and recall at 17/127/1024 frames. The archived integrated-engine and integrated-acoustic suites passed using the isolated renderer. The separate historical A2 receipt negative control requires a matching pitch-final qualification and was outside this release's checks. [Rust tests](../../../build/1.7.1/test.log) · [Replay](../../../build/1.7.1/historical.log) · [Packaged recall](../../../build/1.7.1/packaged-recall.log) · [Browser tests](../../../build/1.7.1/ui.log)

To reproduce the acoustic and timing measurements, build the existing validation host against the same JUCE checkout. Supply a 1.7.0 bundle from the recorded baseline and the extracted 1.7.1 bundle. The Python environment needs NumPy, SciPy, SoundFile and Matplotlib for acoustic analysis. These are optional offline dependencies. The earlier opt-in Rust packaged-recording test expects that host under `build/validation-migration/native-host`. The local run provided a symlink to the Release host.

```sh
cmake -S tools/validation-rs/native -B build/1.7.1/host -DJUCE_PATH="$PWD/JUCE" -DCMAKE_BUILD_TYPE=Release
cmake --build build/1.7.1/host --config Release --parallel 3
run=build/1.7.1
host="$run/host/validation-host_artefacts/Release/validation-host"
old="$run/baseline/source/build/ElectroBow_artefacts/Release/VST3/ElectroBow.vst3"
bundle="$run/extracted/ElectroBow.vst3"
python tools/validation/direct_audition.py "$host" "$old" "$bundle" "$run/listening"
python tools/validation/direct_timing.py "$host" "$old" "$run/baseline/timing.csv" --baseline
python tools/validation/direct_timing.py "$host" "$bundle" "$run/timing.csv"
python tools/validation/direct_timing.py "$host" "$bundle" "$run/stress.csv" --stress 60
python tools/validation/direct_timing.py "$host" "$bundle" "$run/trace-16.csv" --cell 192000 2 16 --seconds 12
```

## Remaining decisions

1. Audition at equal playback level. Compare soft and hard picks, repicks on ringing chords, bends against a held string, and the sound at mute. Assess bow contact, finite sustain, beating, hiss, pumping, pickup identity and factory depth. The musical judgment is pending.
2. Repeat the 192 kHz/16 and /17 timing study in a hardware-paced DAW and investigate late events with host and thread profiling. The offline timings establish throughput on this Mac.
3. For a later revision, collect matched independent performances on the same guitar with documented pickup settings. Use them to evaluate the four-band compromise before adding analysis bands. Strings sharing one band also share its gain, and finite input-driven makeup cannot extend a completely silent string.
