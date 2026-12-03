# ElectroBow Granular 2.0.0 qualification

## Development record

| Phase | Change and files | Evidence |
| --- | --- | --- |
| 0. Baseline | Recorded the old six-parameter EBOW architecture, protected revision, worktree and rollback in `docs/granular/migration.md`. | Original source passed 101 Rust tests. The baseline universal build passed all four CTest targets including the native editor. |
| 1. Foundation | Added `rust/dsp/include/electrobow_granular.h`, a generated physical parameter schema, and a separate Rust ABI. Isolated the historical C++ processor under `Source/legacy/` for the existing integration suite. | Dry equality in mono/stereo, zero latency, malformed FFI arguments, arbitrary block partitioning, disjoint stereo buffers and independent instances. |
| 2. Grain rendering | Added `rust/dsp/src/granular/` and `ffi/granular.rs`. Both slots have bounded schedulers, smooth windows and source-rate playback. | A 440 Hz reference remained within 4 Hz in the measured window at host rates of 32, 48 and 96 kHz. The 96→48 kHz downsampling test checks rejection of an out-of-band tone. Rust allocator instrumentation covered rendering, replacement, reset and Freeze queries. |
| 3. Media management | Added `Source/GranularSamples.{h,cpp}`, JUCE chooser commands, revisioned waveform delivery and worker-owned reclamation. | 8-, 16-, 24-bit and float WAV, 3-frame and 93-second inputs, stereo variable-bitrate MP3, Unicode paths, bad files, moved samples, cancellation, concurrent replacement, destruction and host dirty notifications. |
| 4. Guitar interaction | Added amplitude and transient analysis, performance envelopes, per-slot release and frozen source regions in Rust. | Selective tests change Attack, Attack Response, Sustain, Sensitivity, Dynamics, Persistence, Release and Tail. Other tests count arrivals, measure waveform energy, compare concurrency and verify that a control in A leaves B independent. |
| 5. Editor | Adapted the supplied faceplate into separate artwork layers under `UI/src/assets/granular/`; extended React components, rotary interactions, bridge types, waveform handling and browser tests. | 16 Chromium/WebKit cases passed. The native macOS WebKit test exercised real decoded MP3 waveform data, Freeze, host writes, state delivery and editor reopen. The Linux native WebKitGTK editor passed under Xvfb, including selecting a real MP3 and WAV through the GTK file dialogs and soloing both loaded sources on reopen. |
| 6. State and host | Added the EBG2 state reader, sample references, content matching, Freeze context, native tests and a separate packaged VST3 host. | All seven macOS CTest targets passed in both Debug and Release. The native sample lifecycle suite also passed with C++ ThreadSanitizer instrumentation and the LLVM 23 runtime. The host loaded the actual VST3, recalled a frozen project in another instance and rendered four DI excerpts. Ardour scanned the Linux ARM64 binary, saved two automation points, reopened the session and exported audio using its own engine. |
| 7. Packaging | Updated both workflows, CMake, setup/build/test helpers, release archive checks, version manifests, README and changelog. | Local macOS Debug and universal Release builds succeeded. Both architecture slices are present. The release archive contains the ad-hoc-signed bundle with code permissions preserved. |

## Measured processing

On an Apple M2 Pro, the release-mode Rust workload rendered two five-minute stereo sources simultaneously while varying Texture. One source was 44.1 kHz and the other 48 kHz. At a 96 kHz host rate both required conversion. Each dense case used 750 ms grains, 50 Hz base density and full overlap. Numbers below are p99 block times from one timed run, in microseconds.

| Host rate | 64 frames | Block budget | 512 frames | Block budget |
| --- | ---: | ---: | ---: | ---: |
| 44.1 kHz | 62.2 | 1,451 | 535.5 | 11,610 |
| 48 kHz | 63.0 | 1,333 | 507.8 | 10,667 |
| 96 kHz | 92.7 | 667 | 728.3 | 5,333 |

Peak process RSS was approximately 214 MiB in a separate run of the same long-source workload. The 96 kHz / 64-frame dense case measured 80.2 µs p99 and 184.4 µs maximum in a separate packaged-host run with the WAV/MP3 fixtures. Timing varies with workload, CPU and scheduler. Run the long-source benchmark explicitly as follows.

```sh
cargo test --release --test granular_timing --locked --offline -- --ignored --nocapture
```

A separate native macOS run timed 1,440 calls to the 96 kHz, 64-frame processor while both loader threads replaced their samples. Each of 40 cycles reopened two 93-second mono WAVs at 32 kHz. Freeze was active and both slots were set to maximum density, grain size and overlap. The median callback took 4.0 µs, p99 took 21.7 µs, and the maximum was 95.4 µs. Every measured callback finished inside the 667 µs block budget. Grains fade and rebuild during replacement, so this workload exercises publication and decoder contention at a different grain occupancy than the sustained-density benchmark.

The packaged host subtracts the dry track to measure the added sample signal. RMS amplitudes for the four recorded DI excerpts were 0.00946 for palm muting, 0.01715 for bends, 0.01668 for vibrato and 0.03087 for low E. It writes the audible stereo renders in `granular-fixture/` under the selected native build directory. Source credits are in `tools/validation/fixtures/acoustic/ATTRIBUTION.md`.

Ardour 9.0 on Linux ARM64 exported two seconds at 48 kHz after restoring its saved track and automation. With a silent input the empty-slot control export measured zero RMS. Its frozen two-source session measured 0.03967 left and 0.03945 right. This run used Ubuntu 26.04, GTK 3.24.52 and WebKitGTK 2.52.6. The DAW run was an offline session test.

## Desktop package checks

The Windows Server 2022 x64 runner built the VST3, passed the seven native tests and reopened the WebView2 editor on five consecutive runs. The file-picker test submitted a real MP3 to Sample A and a WAV to Sample B through their Windows dialogs. The editor verified both decoded waveforms, reopened, then rendered each imported sample in isolation. On Linux, the GTK picker driver also exercised real file-list selection with Zenity 4.0.1 and 4.2.1 using an isolated temporary home directory.

## Verification limits

The recorded DI renders support a musician's listening comparison. The production macOS editor opened the expected NSOpenPanel. File acceptance inside its separate system UI process remains a manual macOS check. A live-guitar playing session, physical Intel Mac timing, commercial DAW testing on Windows/macOS, and Apple notarization are outside the completed checks. The extracted macOS archive passed signature verification, and its Intel slice passed the packaged-host recall and audio test through Rosetta on Apple Silicon. Distribution targets are Windows x64, Linux x86_64 and universal macOS. ARM64 Linux was additionally built and exercised locally.
