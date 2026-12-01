# ElectroBow 1.7.2 — Continuous Bow

The macOS universal Release VST3 is ready for the owner's listening evaluation. With factory controls, six equal repicks in a continuous 250 ms phrase recovered **5.27–5.33 dB** each. Version 1.7.1 delivered **2.60–2.61 dB** on the same input. A fading series and an edited Guitar-TECHS take also improved. Two heavily masked or weak recorded inputs still gave little whole-output rise. Musical acceptance remains open. [Installable ZIP](../../../build/1.7.2/ElectroBow-vst3-macos.zip) · [Local listening sampler](../../../build/1.7.2/ElectroBow-1.7.2-audition.zip) · [All 38 listening cases](../../../build/1.7.2/listening/)

## What the baseline reproduced

The owner heard good polyphony, glitch-free playing and a satisfying entrance in 1.7.1. During uninterrupted playing the entrance stayed open and later attacks sounded like distorted guitar. The baseline was clean commit `c6091ba5dd79ce904b50194918dcadf6690f8083`. Its archived, extracted VST3 image matched the 1.7.1 qualification SHA-256. Before editing the production DSP we rendered equal, quieter and louder repicks, a GLines1 excerpt and a hammer-on/pull-off excerpt. A disposable build captured the actual crossover samples, pre-swell levels, applied gains, post-rounding signal and output around protection. The uninstrumented VST3 supplied the comparison audio. [Baseline traces and WAVs](../../../build/1.7.2/baseline/listening/) · [Offline observer](../../../tools/validation/continuous_trace.py)

On the first equal attack the old factory output gained 13.63 dB between the early and recovery windows. On the second attack the lowest band's applied gain stayed above 0.84 and the next band's above 0.68 in the first 30 ms. The bowed follower had nearly caught the input. The first six quieter repicks progressively lost their rise. Disabling Saturation or Noise on the third equal attack changed its measured rise by less than 0.02 dB. The limiter delivered unity gain throughout. Makeup contributed to the tail level, and the nonlinear stage produced measurable products, but neither explains the missing rise on this input. [Baseline band plot](../../../build/1.7.2/baseline/listening/equal/trace.png) · [Per-stage measurements](../../../build/1.7.2/baseline/listening/equal/analysis.json)

## Signal flow and tuning

```text
DI → input sanitation and meter → complementary 200 / 800 / 3000 Hz splitter
                                    ├─ band crests, local growth and spectral shares
                                    ├─ sharper analysis-only upper residual
                                    └─ four independent, continuous band gains per channel
                                         ├─ shaped source sum ───────────────────┐
                                         └─ protected band-local decay makeup    │
                                              → rounding, friction, tilt, modes  │
                                              → colored source sum               │
                                                       ↓                         ↓
                                                     Character interpolation → Out
                                                               → linked peak protection
```

| Stage | Shipping tuning and reason |
| --- | --- |
| Measurement | Causal peak buckets span approximately 1 ms. The previous and unfinished 12 ms groups retain crests through low-string half cycles. Bass-to-treble crest rise constants are 4, 2.5, 1.5 and 1 ms. Release constants are 20, 14, 9 and 7 ms. The local baseline takes 45 ms. A first pass using individual short buckets produced spurious responses on a steady harmonic-rich low E. |
| Local evidence | Use positive amplitude excess above 1.08 × local baseline, smoothed crest growth, and increases in normalized band shares. Amplitude normalization has a 0.001 FS denominator floor. Band-share normalization has a 0.002 FS floor. Confidence rises from zero at 0.00055 FS to full at 0.0018 FS. Upper share growth supports only regions with local evidence. Bounded ratios preserve sensitivity to ordinary changes in pickup level. |
| Additional pick evidence | Two first-order high-pass sections sharpen the existing upper residual at 4.2 kHz, with the coefficient frequency capped at 0.35 × sample rate. This tap feeds analysis only. A 14 ms crest must exceed 1.5 × its 45 ms baseline. Confidence increases between 0.0004 and approximately 0.001 FS. Local crest departure above 4.5% corroborates a newly picked or damped region. This contribution is capped at 0.85. It improved the P1-204 edited take in comparison with the four-band-only trial. |
| Entrance and repicks | The original 18 ms peak decay, 5 ms level smoothing and 1.10 opening factor shape entrances. The bowed follower now also sees the locally held pre-swell reference, which falls on a mute. This reduces gain modulation from beating. Each band follows its articulation attenuation target with a 1.2 ms closing time and Attack-derived recovery. Depth scales as Attack / (Attack + 9 ms). Target attenuation is 0.84 × depth × strength × (1 − 0.33 × outstanding attenuation). Existing attenuation limits subsequent closure. The tighter of the entrance and contact gains shapes the sample. |
| Speed and automation | Recovery retains the dial's nominal 90% rise and band weights 0.85, 0.95, 1.10 and 1.25. Frequent strokes encounter outstanding attenuation, reducing their available depth. There is no refractory lockout. Static Attack zero passes the original articulation. Automated controls retain the 12 ms interpolation. |
| Sustain and color | Makeup continues to use the 120 ms crest and 900 ms reference on the input side of the swell, with the existing 35/12 ms rise/withdrawal and crest headroom cap. Contact gain scales just the additional lift in that band. Low-band rounding takes its drive from the shaped sample before makeup and applies the resulting ratio to the supported sample. The existing friction, tilt and two short body modes feed the Character blend. |
| Stream | The audio bands remain amplitude-complementary. A sample can reach output immediately. The next analysis bucket can influence only subsequent samples. Histories follow stream time across host blocks and reset deterministically. All production storage is fixed or prepared. The callback has bounded loops and no allocation, locks, logging or I/O. |

The shipping constructor goes directly to this effect with default features and with `i1-replay`. Both sides of Character contain articulation. The historical FilterBank C API and its separate Attack stage remain available. No pitch, MIDI, voice allocation, synthesized carrier, lookahead or host tempo enters the path. JUCE identities, six parameter IDs and ordering, defaults, automation, state readers, UI architecture, tail report and bypass ramp are preserved. Recalled sessions use the new sound. [Detector](../../../rust/dsp/src/effect/articulation.rs) · [Envelopes](../../../rust/dsp/src/effect/envelope.rs) · [Mix](../../../rust/dsp/src/effect/mod.rs) · [C entry-point regressions](../../../rust/dsp/tests/direct_effect.rs)

## Measured output during continuous playing

All stroke values below use raw, unmatched package output. For each event, compute the output/input RMS gain over 2–12 ms, then over 52–80 ms at moderate spacing. Subtract the early gain in dB. Short-interval tests shorten the second window to end before the next pick. The CSV also records the early peak ratio and the first trailing 8 ms window reaching 90% of the measured dB rise. This endpoint describes these measurement windows. The source continues across event boundaries. [All 420 matrix rows](../../../build/1.7.2/measurements/strokes.csv) · [Final band plot](../../../build/1.7.2/stages/equal/trace.png)

| 250 ms phrase, factory controls | First attack | Subsequent strokes in playing order, dB |
| --- | ---: | --- |
| Equal, 1.7.1 | 13.63 | 2.60, 2.61, 2.61, 2.61, 2.61, 2.60 |
| Equal, 1.7.2 | 13.19 | 5.27, 5.27, 5.31, 5.33, 5.31, 5.28 |
| Progressively quieter, 1.7.1 | 13.63 | 2.24, 1.97, 1.67, 1.32, 0.98, 0.63 |
| Progressively quieter, 1.7.2 | 13.19 | 4.80, 4.52, 4.22, 3.73, 3.18, 2.45 |
| Progressively louder, 1.7.1 | 13.60 | 1.26, 1.60, 1.93, 2.23, 2.49, 2.73 |
| Progressively louder, 1.7.2 | 13.17 | 4.03, 4.46, 4.76, 5.08, 5.32, 5.50 |

On the third equal stroke, 1.7.1 went from −2.44 to +0.16 dB, reaching the recovery criterion at 28 ms. Version 1.7.2 went from −5.77 to −0.51 dB at 59 ms. The peak over the first 12 ms passed at −0.09 dB in 1.7.2 versus −0.74 dB previously. The stronger envelope rise is audible-level shaping over several milliseconds. The first sample peak can escape causal detection. [Old stage rows](../../../build/1.7.2/baseline/listening/equal/analysis.json) · [New stage rows](../../../build/1.7.2/stages/equal/analysis.json)

| Spacing | 1.7.2 later rise at 50 ms Attack | Later recovery-window gain at 500 ms Attack |
| ---: | ---: | ---: |
| 500 ms | 6.17–6.25 dB | −6.28 to −6.18 dB |
| 250 ms | 5.27–5.33 dB | −6.24 to −6.09 dB |
| 125 ms | 3.60–4.45 dB | −5.16 to −4.43 dB |
| 83 ms | 2.66–4.93 dB | −5.28 to −2.99 dB |
| 62.5 ms | 0.75–4.94 dB | −6.51 to −2.21 dB |

The C entry-point regression measured each later whole stroke at every spacing for Attack settings 0, 25, 50, 100, 200 and 500 ms. All retained more than one quarter of input RMS. Attack-only recovery on the steady low E, harmonic-rich waveform, slow and fast vibrato, bend and hum stayed within 0.001 dB of unity after the entrance. The largest dip on the slide was 0.021 dB. A deep 5 Hz beat produced 0.90 dB of gain variation, down from 2.79 dB. Smooth amplitude modulation and low-level noise produced worst dips of 0.002 and 0.16 dB. [Negative controls](../../../build/1.7.2/measurements/negative.csv)

## Polyphony

The regression fits the injected ringing and replenished components jointly, including the pick partials and their known decay. Ringing change compares 2–20 ms after the pick with the preceding 28–4 ms. Fresh recovery compares early and 52–80 ms output/input component gains. These short-window estimates describe the controlled mixtures.

| Ringing / repicked | 1.7.1 ringing dip | 1.7.2 ringing dip | 1.7.1 fresh rise | 1.7.2 fresh rise |
| --- | ---: | ---: | ---: | ---: |
| 82 / 660 Hz | 0.07–0.11 dB | 0.74–1.03 dB | 1.03–1.08 dB | 2.44–3.38 dB |
| 1450 / 110 Hz | 0.97–0.98 dB | 2.79–2.80 dB | 0.74 dB | 0.70–0.71 dB |
| 98 / 147 Hz, shared low band | 0.19–1.18 dB | 0.40–2.20 dB | 0.65–1.08 dB | 0.62–3.04 dB |

The inverse case gained little and cost nearly 3 dB on the high component. This is a material limitation of the broad-band mixture. Stronger treble coupling in the tuning trial pushed that dip beyond 3 dB. The shipping cap favors continuity. All 15 established lines measured through five repeated and changing strums survived at full Character, within +0.47 to +1.02 dB of their DI projections. [Component gains](../../../build/1.7.2/measurements/continuity.csv) · [Changing voicings](../../../build/1.7.2/measurements/chords.csv)

## Recorded guitar and listening

Start with the unedited GLines1 and riff performances at factory settings. Compare the second and later attacks, then play the hammer-on/pull-off, bend, vibrato, palm mute and layered D chord at full Character. The sampler includes original DI, both versions at factory and full Character, both Attack-only renders and 1.7.2 at factory with Saturation disabled. Each matched WAV uses one constant whole-phrase RMS multiplier with shared peak headroom. The full directory also contains float WAVs at the original measurement level, the gains and provenance. The Vaisvil bow strokes are separate acoustic references. Q recordings and their derivatives are for local evaluation. Historical fixture hashes and credits were verified. [Listening folder](../../../build/1.7.2/listening/) · [Source credits and matching gains](../../../build/1.7.2/listening/measurements.json)

The edited Guitar-TECHS P1-204 sequence uses seven progressively quieter copies at 250 ms spacing. New picks damp earlier copies with a 9 ms time constant, retaining 55% of their vibration. Factory recovery on the six later picks changed from 3.70, 2.90, 2.67, 2.57, 2.45, 2.28 dB to **5.02, 4.53, 4.27, 3.90, 3.12, 2.58 dB**. P1-60 already had substantial attack recovery in 1.7.1. The weaker P2-204 stayed around 0.8–1.0 dB. In the FreePats low-E stress edit each new take overlaps all surviving tails at full level. Several later attacks had essentially zero whole-output rise on both versions. Those edits have known start times. Natural recorded performances have no reference pick annotations. [Edited P1-204 plot](../../../build/1.7.2/stages/edited-TECHS-P1-204/trace.png) · [Low-E stress plot](../../../build/1.7.2/stages/edited-overlapping-low-E/trace.png) · [Natural phrase plot](../../../build/1.7.2/stages/GLines1/trace.png)

## Distortion and output protection

At full Character and Saturation, the 187/233 Hz decaying two-tone test exposed products before and after rounding. Between 550 and 950 ms the 141 Hz product at the supported stage was −38.86 dBc in 1.7.1 and −38.63 dBc in 1.7.2. The amplitude-dependent makeup already modulates the signal. Rounding then raised the old product to −33.43 dBc. Driving the transfer from the shaped input held the new product to −37.30 dBc. Final readings were −33.45 and −37.35 dBc. The rounding-stage difference fell from 3.74% to 0.85% of supported RMS in that interval. [Before](../../../build/1.7.2/baseline/listening/decay-products.json) · [After](../../../build/1.7.2/stages/decay-products.json)

Steady 200 Hz tests at 0.05, 0.25 and 0.6 FS delivered third harmonics at −65.92, −41.12 and −34.36 dBc in both builds. Steady two-tone IMD was −34.83 dBc and the 9.7 kHz foldback probe was −85.08 dBc. On GLines1 the factory Saturation-off difference fell from 0.67% to 0.56% of output RMS. The Noise-off difference was 3.53% on both. Across the nine monitored factory phrases the linked protector applied zero reduction. Timbre and sustain can still affect the listener's impression. [Package qualification and control ablations](../../../build/1.7.2/listening/measurements.json) · [Stage comparisons](../../../build/1.7.2/stages/)

## Callback deadlines and storage

A native Release JUCE host loaded each extracted Release bundle on an Apple M2 Pro running macOS 26.5.1. Both matrix runs used the same six-second input cycle, warm-up, two wall seconds per cell, mono and stereo layouts, and 16-, 17- and 64-frame buffers. Timing brackets cover the complete plugin callback. These are unpaced host measurements.

| Stereo, 64 frames | 1.7.1 mean | 1.7.2 mean | 1.7.2 mean deadline use |
| --- | ---: | ---: | ---: |
| 44.1 kHz | 5.98 µs | 6.77 µs | 0.47% |
| 48 kHz | 5.90 µs | 6.75 µs | 0.51% |
| 96 kHz | 5.86 µs | 6.71 µs | 1.01% |
| 192 kHz | 5.85 µs | 6.75 µs | 2.02% |

At 48 kHz / 64 stereo the complete change cost 0.85 µs per callback, approximately 14%. In separate four-second runs the four-band-only candidate averaged 6.77 µs and the final candidate averaged 6.86 µs. The additional upper-residual analysis cost approximately 0.09 µs per callback in that comparison. It raised P1-204's second-pick recovery from 3.41 to 5.02 dB. The stereo stream now occupies 1,688 fixed bytes, up from 1,024. Of the 664-byte increase, 88 bytes cover the additional residual analysis and its coefficient. Crossover scratch still uses 32 bytes per prepared frame. No new audio buffer or fixed delay is required. [Filter-cost runs](ELECTROBOW_1_7_2_CALLBACK_TIMING.csv) · [Four-band trial](../../../build/1.7.2/four-band/P1-204.json) · [Measured storage](../../../build/1.7.2/storage.log)

**Deadline qualification remains open.** The 1.7.1 matrix had 11 wall-time misses across 23,992,305 callbacks. The 1.7.2 matrix had three across 21,816,017 callbacks, including one at 96 kHz / 17 stereo with enclosing thread time over deadline. In six-second focused 192 kHz stereo runs, 16 and 17 frames each had 18 wall-time misses. The 16-frame maximum was 432 µs against an 83.3 µs deadline. The 17-frame maximum was 14.72 ms against 88.5 µs, with one enclosing thread time over deadline. The measurements do not identify the cause of the outliers. The 15-second mixed-partition stress run covered 128,601,012 frames and 206 resets with zero misses. A hardware-paced DAW remains the appropriate place to assess dropouts. [All timing rows](ELECTROBOW_1_7_2_CALLBACK_TIMING.csv) · [16-frame misses](../../../build/1.7.2/trace-16.misses.csv) · [17-frame misses](../../../build/1.7.2/trace-17.misses.csv)

## Build, compatibility and reproducibility

The universal Release package contains arm64 and x86_64. The final extracted executable matches the staged build, carries bundle version 1.7.2 and passes strict ad-hoc signature verification. The ZIP SHA-256 is `be5e3e16e91db88e6644a43312af975056ae20514a12b8154d4d5d0f5836e3a8`. The extracted image SHA-256 is `91bcc9369ea5c5ebf9ec25fb7a36ddcbdcd20ab135311c991af9e51b39f2d825`. The translated Intel host and native arm64 host delivered bit-identical GLines1 stereo at blocks 17 and 127. Physical Intel hardware, Windows, Linux, notarization and interactive DAW evaluation were outside this local build. [Extracted VST3](../../../build/1.7.2/extracted/ElectroBow.vst3/) · [Final link](../../../build/1.7.2/final-link.log) · [Translated host results](../../../build/1.7.2/translated-intel.json)

- Default DSP and replay builds each passed 90 unit tests, eight Direct entry-point tests and three other integration tests. The single ignored historical timing test passed separately. Formatting and strict Clippy passed in both workspaces. The allocator tests observed no callback or reset heap operations. [Default](../../../build/1.7.2/test.log) · [Replay](../../../build/1.7.2/replay.log) · [Historical timing](../../../build/1.7.2/archived-timing.log)
- All four Release CTest targets and all 22 Chromium/WebKit UI tests passed. The host checks include scaled stereo, automation, bypass, state migration, oversized and variable blocks. An intermediate build failed scaled stereo at 8 kHz. Clamping normalization denominators restored scale invariance at active levels and the existing test passes at its original tolerance. [CTest](../../../build/1.7.2/ctest.log) · [UI](../../../build/1.7.2/ui.log)
- The validation workspace, archived integrated engine and acoustic replays, packaged ABI/VST3 parity, legacy state and four recorded preset recalls passed. The extracted plugin reported zero latency. At 12 rates from 1 to 384 kHz, mono and stereo, neutral reconstruction error was at most 1.49 × 10⁻⁸ FS. Full-depth partition error was zero. Offline traced final output matched the independently hosted factory output exactly on all nine monitored inputs. [Package suite](../../../build/1.7.2/package.log) · [Recorded recalls](../../../build/1.7.2/packaged-recall.log) · [Replay engine](../../../build/1.7.2/historical-engine.log) · [Replay acoustics](../../../build/1.7.2/historical-acoustic.log)

The local checks used the following commands from the repository root, with Cargo on PATH. The first build used the repository's universal build helper, and the final relink used its existing Release tree.

```sh
cargo test --locked --offline
cargo fmt --all -- --check
cargo clippy --all-targets --locked --offline -- -D warnings
cargo clippy --all-targets --features i1-replay --locked --offline -- -D warnings
cargo test --release --features i1-replay --locked --offline
cargo test --release --locked --offline --test direct_effect
cargo test --release --locked --offline prepared_storage_depends -- --nocapture
cargo test --release --locked --offline isolated_read_cost -- --ignored --nocapture
cargo fmt --all --manifest-path tools/validation-rs/Cargo.toml -- --check
cargo clippy --all-targets --locked --offline --manifest-path tools/validation-rs/Cargo.toml -- -D warnings
cargo test --release --locked --offline --manifest-path tools/validation-rs/Cargo.toml
python3 build.py --cmake-arg 'CMAKE_OSX_ARCHITECTURES=arm64;x86_64'
cmake --build build --config Release --parallel 6
python3 run_tests.py
(cd UI && npm run format:check && npm test)
cargo test --release --locked --offline --manifest-path tools/validation-rs/Cargo.toml --test packaged_recordings -- --ignored --nocapture
export ELECTROBOW_VALIDATION_OUT="$PWD/build/1.7.2/historical"
cargo run --release --locked --offline --manifest-path tools/validation-rs/Cargo.toml -- package
cargo run --release --locked --offline --manifest-path tools/validation-rs/Cargo.toml -- integrated-engine
cargo run --release --locked --offline --manifest-path tools/validation-rs/Cargo.toml -- integrated-acoustic
```

The previous release supplied the local validation host, pinned baseline bundle and offline Python environment. On a fresh machine, build the JUCE host using the instructions in the 1.7.1 readiness report and supply its baseline bundle plus NumPy, SoundFile, SciPy and Matplotlib. The observer copies the Rust sources into a temporary directory, adds trace taps to that copy and compiles a standalone offline executable.

```sh
run=build/1.7.2
py=build/1.7.1/analysis-env/bin/python
host=build/1.7.1/host/validation-host_artefacts/Release/validation-host
old=build/1.7.1/extracted/ElectroBow.vst3
bundle="$run/extracted/ElectroBow.vst3"
mkdir -p "$run/baseline" "$run/package" "$run/extracted"
git archive c6091ba5dd79ce904b50194918dcadf6690f8083 rust/dsp | tar -xf - -C "$run/baseline"
cp -R build/ElectroBow_artefacts/Release/VST3/ElectroBow.vst3 "$run/package/"
(cd "$run/package" && zip -qr ../ElectroBow-vst3-macos.zip ElectroBow.vst3)
unzip -qo "$run/ElectroBow-vst3-macos.zip" -d "$run/extracted"
codesign --verify --deep --strict "$bundle"
lipo -archs "$bundle/Contents/MacOS/ElectroBow"
python3 tools/validation/continuous_trace.py "$run/baseline/rust/dsp/src" "$run/baseline/trace"
python3 tools/validation/continuous_trace.py rust/dsp/src "$run/trace"
"$py" tools/validation/continuous_audition.py "$host" "$old" "$run/baseline/trace" "$run/baseline/listening"
"$py" tools/validation/continuous_audition.py "$host" "$bundle" "$run/trace" "$run/stages" --compare "$old"
"$py" tools/validation/continuous_qualification.py "$host" "$old" "$bundle" "$run/measurements"
"$py" tools/validation/direct_timing.py "$host" "$old" "$run/baseline/timing.csv" --blocks 16 17 64
"$py" tools/validation/direct_timing.py "$host" "$bundle" "$run/timing.csv" --blocks 16 17 64
"$py" tools/validation/direct_timing.py "$host" "$run/four-band/ElectroBow.vst3" "$run/four-band/timing.csv" --cell 48000 2 64 --seconds 4
"$py" tools/validation/direct_timing.py "$host" "$bundle" "$run/focused.csv" --cell 48000 2 64 --seconds 4
"$py" tools/validation/direct_timing.py "$host" "$bundle" "$run/trace-16.csv" --cell 192000 2 16 --seconds 6
"$py" tools/validation/direct_timing.py "$host" "$bundle" "$run/trace-17.csv" --cell 192000 2 17 --seconds 6
"$py" tools/validation/direct_timing.py "$host" "$bundle" "$run/stress.csv" --stress 15
```

**Owner decision pending.** Play an uninterrupted melody, quieter repicks and an overlapping chord passage with the factory settings. The remaining musical question is whether later picks have enough bowed elevation while the previous strings keep ringing. The regressions establish measurable behavior. The owner supplies that listening judgment.
