# Changelog

All notable changes to ElectroBow are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.0.3] - 2026-12-05

### Fixed

- Removed the focus outline during pointer adjustment of rotary knobs. Keyboard focus and the numerical value readout remain visible during their respective interactions.
- The editor displays restored host parameter values and Freeze state from its first panel render.

### Changed

- Reduced editor startup time and idle work by skipping duplicate native state messages and avoiding renders of unchanged knobs.
- Reduced parameter acknowledgment payloads while preserving host automation gestures and every parameter write. [Editor performance report](https://github.com/leprpht/electro-bow/blob/v2.0.3/docs/granular/editor-startup-2.0.2.pdf)

## [2.0.2] - 2026-12-05

### Changed

- Redesigned the ElectroBow Granular editor with a textured ivory faceplate, raised dials with copper pointers, recessed waveform displays, and a Freeze lever with a state indicator.
- Kept all 24 rotary controls, both sample slots, and host automation behavior intact. [Before](docs/granular/editor-before.png) · [After](docs/granular/editor.png)

## [2.0.1] - 2026-12-04

- Rebalanced the two granular layers with energy-based overlap compensation, a wider Level range and a stronger response to ordinary guitar input.
- Extended drift, texture and dense scheduling. Position can move a frozen region, and the waveform marker follows the latest grain.
- Added separate stereo stems, gain measurements and five-point audio sweeps for both sample slots.

## [2.0.0] - 2026-12-03

### Added

- ElectroBow Granular, a side-by-side VST3 effect by Unholy People. The original ElectroBow plug-in identity remains available for 1.x sessions.
- Two independent, pitch-preserving granular layers controlled by guitar articulation and dynamics, with a direct stereo guitar path and a mechanical Freeze toggle.
- Background WAV and MP3 import, waveform overviews, per-slot cancellation and replacement, and versioned sample references with missing-file recovery.
- A reference-derived offline editor with 24 rotary controls, host gestures and keyboard adjustment. The Rust, JUCE and TypeScript layers share the parameter schema.
- Packaged VST3 render and recall tests, native editor coverage on Linux under Xvfb, and platform-specific release archives.

### Qualification

- The packaged VST3 rendered recorded guitar and restored a frozen session. Linux Ardour also recalled automation and exported audio. A musician’s listening pass and live-guitar evaluation are pending.
- The universal macOS bundle is ad-hoc signed. Apple notarization and commercial DAW testing on macOS and Windows are pending.

## [1.7.2] - 2026-12-01

### Changed

- Fresh picking energy can produce another swell during an uninterrupted phrase. The four frequency regions respond locally, with bounded depth during fast playing.
- Established crests keep the entrance swell open across beating. Local sustain makeup withdraws during re-articulation, and low-band rounding takes its drive from the shaped guitar before makeup.
- Added packaged comparisons with 1.7.1, per-stroke measurements, continuous-phrase C entry-point regressions and matched guitar listening files. [Release readiness and listening guide](docs/implementation/status/ELECTROBOW_1_7_2_RELEASE_READINESS.md)

## [1.7.1] - 2026-12-01

### Changed

- ElectroBow Direct processes the guitar waveform at every supported sample rate. Full Bow Character carries chords, overlapping strings, bends and vibrato through a four-band swell and adaptive sustain.
- Noise draws on the guitar's upper frequencies and adds string-driven friction texture. Saturation rounds the lower bands. Spectral Movement follows the brightness of the playing.
- The six automation IDs, control ranges, factory settings and v1–v5 session readers are preserved. Recalled projects have the new sound. The plugin reports zero latency and a shorter tail at conventional rates.
- The 1.7.0 physical instrument remains available in the offline replay harness. [Engineering and audition report](docs/implementation/status/ELECTROBOW_1_7_1_RELEASE_READINESS.md)

## [1.7.0] - 2026-11-29

### Changed

- Single guitar notes can now drive a sustained bowed string. Bow Character blends the picked sound into the modeled pickup response as the note is recognized. Attack sets how quickly the bowed sound comes forward.
- Pitch tracking checks for energy in the guitar analysis band before starting a stroke. Isolated high-frequency tones leave the bowed voice idle.
- Bends, vibrato and continuous slides retune the sounding string. A distinct repick starts a fresh stroke. Muting releases the note, and a fading input has a finite hold.
- Noise adjusts the brightness of the modeled pickup. Saturation adjusts bow pressure. Spectral Movement controls how quickly the bowed tone follows supported changes in the guitar's harmonics.
- The six automation IDs and saved-session readers are preserved. Existing presets can sound different through the new engine.

### Compatibility and limitations

- The bowed engine operates at 32–192 kHz and follows one note per input channel. Chords and close intervals can give ambiguous results. When pitch support is insufficient for a new stroke, the Attack-shaped guitar remains audible.
- The first bowed response takes time to acquire. Some recorded attacks, including low E, take longer. Other supported host rates use the previous timbral processor.
- The host reports zero fixed latency and a 1.25-second tail at synthesis rates. The locally tested package is a universal macOS VST3. Qualification and owner listening are recorded in the [release-readiness assessment](docs/implementation/status/ELECTROBOW_1_7_0_RELEASE_READINESS.md).

## [1.6.0] - 2026-11-22

### Changed

- Replaced the plugin's bow emulation with an eight-mode Rust instrument. Attack shapes the excitation, Bow Character blends in the resonant body, and the three texture dials shape its drive and spectral balance.
- Unified host automation and the faceplate around six controls. Existing sessions recover the surviving dial values and play through the new instrument.

### Removed

- Retired the host-only Sustain, Resonance, Bow Pressure, Bow Speed and Bow Friction parameters.

## [1.5.4] - 2026-11-21

### Changed

- Changed Rust codebase layout.
- Moved C entry points into ffi module. 

### Added

- Added signal path tests.

## [1.5.3] - 2026-11-21

### Changed

- Rebuilt the editor from the Electro-Bow reference faceplate with six rotary controls.
- Added string-driven Noise, low-mid Saturation, and Spectral Movement under the Bow Character control.
- Added output trim from mute to +6.02 dB with unity at noon. Earlier sessions recall their original settings with the new textures off.

## [1.5.2] - 2026-11-21

### Fixed

- Bow character knob now better represents the characteristics of using
  the bow on the guitar.
- Lowered noise presence.
- Fixed the behavior of Sustain, Resonance and Bow Friction knobs

## [1.5.1] - 2026-11-20

### Added

- Added focused Rust unit tests for the output protector, Attack, Bow Character,
  and filter bank, with each component's tests beside its implementation.
- Added browser tests for rotary controls, native parameter updates, tuner
  telemetry, and the embedded vintage editor.
- Documented the Rust DSP C API and its ownership and buffer contracts.

### Changed

- Redesigned the editor as a vintage instrument faceplate with rotary controls,
  a guitar tuner, bundled typography, and a larger native editor window.
- Moved instrument styles into typed TypeScript modules and made inactive
  controls explicit while preserving Attack Reduction and Bow Character control.
- Replaced repository shell hooks with the pre-commit framework for formatting
  and release-tag changelog validation, including multi-tag pushes.

### Fixed

- Prevented CMake's frontend source glob from including generated assets and
  installed dependencies.
- Reduced Linux CI dependency download delays by bypassing the slow Azure
  Ubuntu mirror, bounding downloads, and combining package installation steps.
- Pinned Windows build and release jobs to Windows Server 2022 to avoid native
  browser startup failures on the newer Server 2025 runner image.

## [1.5.0] - 2026-11-20

### Added

- Added Rust DSP processing for bow character, attack shaping, and final output
  protection, with audio comparison examples and validation coverage.
- Added portable CI and release build support for the Rust DSP integration.

### Changed

- Migrated the filter-bank DSP implementation to Rust and integrated it into the
  CMake build and plugin processing path.
- Improved bow-character processing and upper-band attack shaping for more
  controlled transients and continuous realtime response.
- Enabled project formatters through the development settings and Git hooks.

## [1.4.0] - 2026-11-14

### Added

- Added Windows and macOS editor smoke tests that open and reopen the production
  UI and verify embedded assets, styles, and the native plugin-state connection.
- Added native error messages for unavailable WebView2 and browser data-folder
  creation failures, with installation and troubleshooting guidance.

### Changed

- Use the native WebKit backend on macOS and select WebView2 only on Windows.
- Updated the test wrapper to build the editor smoke tests on Windows and macOS.
- Improved Windows setup and Git hook tooling for frontend dependencies and formatting.

### Fixed

- Fixed Windows UI startup by statically linking the WebView2 loader, removing
  the dependency on a separate DLL and preventing an incompatible IE fallback.
- Store Windows browser data in a writable, plugin-specific folder under
  `%LOCALAPPDATA%` instead of beside the DAW executable.

## [1.3.6] - 2026-10-04

### Changed

- Finalized the realtime MVP review with the existing per-voice pitch stability,
  contextual harmonic handling, physical-pluck trigger separation, polyphonic
  continuity, and continuous input-dynamics behavior preserved.
- Made embedded UI asset URLs relative and hardened JUCE resource-provider path
  handling across WebView2/WebKit URL forms, preventing valid bundled assets
  from being reported as missing during page startup.
- Confirmed the existing implementation with the automated pitch, trigger,
  dynamics, analyzer, voice-manager, and processor tests.

## [1.3.5] - 2026-10-03

### Added

- Added retriggering for distinct plucks and attacks during sustained notes.
- Added expanded pitch-detector and bow-trigger coverage for sustained and repeated attacks.

### Changed

- Preserved bow attacks when analyzer refreshes arrive before the attack envelope completes.
- Updated the test build to exercise plugin processing and bow synthesis code directly.

## [1.3.4] - 2026-10-03

### Added

- Added continuous input-dynamics tracking for more musical intensity throughout each note.

### Changed

- Applied the continuous input envelope to bow excitation and voice rendering while keeping attack detection separate.
- Reformatted pitch-detector tests for consistency.

## [1.3.3] - 2026-10-03

### Changed

- Added per-voice pitch candidate, confidence, stability, and confirmed-pitch tracking.
- Preserved active voices through short unreliable analysis gaps with voice-local grace state.
- Improved harmonic continuity handling for temporary octave and partial detections.

### Fixed

- Prevented transient fundamental/harmonic/fundamental observations from retriggering one physical pluck.
- Prevented weak one-frame spectral residues from creating unwanted voices.

## [1.3.2] - 2026-10-03

### Changed

- Improved voice continuity during unreliable spectral analysis frames.
- Added per-voice pitch smoothing and safer releasing-voice reuse.
- Applied input dynamics continuously to bow excitation and voice envelopes.

### Fixed

- Prevented pitch-analysis dropouts and physical release transitions from causing unwanted retriggers.

## [1.3.1] - 2026-10-02

### Fixed

- Fixed release archives so the Windows `ElectroBow.vst3` package is placed at the archive root and contains its platform binary.
- Added release validation to prevent publishing incomplete VST3 artifacts.

### Changed

- Documented VST3 installation in FL Studio and clarified that releases do not include a VST2 `.dll`.

## [1.3.0] - 2026-10-02

### Added

- Added an embedded React/Tailwind user interface for monitoring pitch, tracking confidence, active voices, and plugin parameters.
- Added a JUCE WebView bridge for synchronizing plugin state and parameter changes with the frontend.

### Changed

- Improved polyphonic voice tracking stability and preserved input dynamics during analysis dropouts.
- Updated cross-platform CI and release builds to generate the frontend bundle and package the embedded UI.

## [1.2.3] - 2026-10-02

### Fixed

- Improved voice stability during polyphonic pitch analysis.
- Prevented weak or noisy FFT frames from clearing all currently detected voices.
- Improved voice continuity during temporary pitch-analysis dropouts.
- Prevented YIN pitch-tracking confidence from affecting voice volume.
- Kept voice strength based on the spectral strength estimate instead of pitch-tracker confidence.
- Improved pitch correction stability by limiting YIN corrections to a reasonable pitch range, reducing unwanted octave and harmonic jumps.

## [1.2.2] - 2026-10-01

### Changed

- Improved realtime bow tracking and physical attack detection.
- Improved voice management and analysis-generation handling for more stable realtime processing.

### Fixed

- Fixed realtime stability issues in bow-trigger and voice-processing behavior.

## [1.2.1] - 2026-10-01

### Changed

- Improved pitch detection and voice processing with more reliable analysis and reset behavior.
- Replaced note release decay with configurable natural resonance for more natural bowed-string behavior.

### Fixed

- Fixed natural resonance and note release behavior.

## [1.2.0] - 2026-10-01

### Added

- Added isolated polyphonic voice tracking with stable analyzer voice IDs.
- Added spectral analysis for improved tracking of polyphonic input.
- Added a Python test wrapper for configuring, building, and running the test suite.
- Added tests for isolated voice buffers, guitar-like harmonics, weak fundamentals, continuous pitch bends, and noise rejection.

### Changed

- Improved polyphonic pitch detection and voice matching when tracked frequencies cross.
- Improved resource management for isolated audio input analysis.
- Improved Windows build and configuration workflows, including operation without Python.

## [1.1.0] - 2026-09-30

### Added

- Added polyphonic pitch detection for chord input.
- Added bowed-string voice synthesis with configurable attack and release envelopes.
- Added bow-trigger processing for note release detection.
- Added cross-platform automated builds and pitch-detector tests for Windows, macOS, and Linux.
- Added CMake, Python, and batch build helpers for local development.
- Added clang-format and clang-tidy configuration, a formatting pre-commit hook, and VS Code settings.

### Changed

- Improved pitch detection and plugin processing for polyphonic input.
- macOS CI and release builds now produce universal Apple Silicon and Intel binaries.
- CI and release builds now use parallel compilation and compiler caching.

### Fixed

- Fixed Linux test linking and added the JUCE dependencies required by Linux builds.

## [1.0.3] - 2026-09-28

### Fixed

- Fixed cross-platform release packaging in the GitHub Actions workflow.
- Added the Linux fontconfig build dependency required by JUCE.
- Added the Linux XInput dependency required by JUCE.

### Changed

- Enabled parallel builds in the cross-platform build script.
- macOS release artifacts now include both Intel and Apple Silicon architectures.

## [1.0.0] - 2026-09-28

### Added

- Initial public release of the ElectroBow VST3 plugin.
- Cross-platform CMake build for Windows, macOS, and Linux.
