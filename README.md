# ElectroBow Granular 2.0.2

ElectroBow Granular is a VST3 audio effect by Unholy People. Insert it on a mono or stereo guitar track. Select **Sample A** or **Sample B** to import a WAV or MP3, then play. Each slot produces its own cloud of overlapping grains at the original sample pitch. The direct guitar passes through at unity with zero reported latency. Empty slots are silent.

![ElectroBow Granular with two user-loaded waveforms and Freeze engaged](docs/granular/editor.png)

**Freeze** captures generation strength and the two current source regions. Once engaged, Freeze can sound with the guitar silent. Size, density, overlap, texture and level continue to shape it. Position moves the frozen region manually. Drift resumes when Freeze is released. The DAW must keep processing the effect for its tail to play.

The [2.0.1 audio measurements](docs/granular/quality-2.0.1.md) include matched before-and-after gain budgets, control sweeps and platform verification.

## Playing the controls

| Control | What changes |
| --- | --- |
| Attack / Sustain | Time for grain generation to rise after an attack / maintained intensity during playing |
| Release / Tail | Time for new grain generation to fall / decay of grains already sounding, bounded by their remaining duration |
| Sensitivity / Attack Response | Activity threshold / extra intensity from a sharp pick |
| Dynamics / Persistence | How much playing level affects intensity / time held after activity falls |
| Grain Size / Density | Grain duration in milliseconds / base arrivals per second at full intensity |
| Position / Position Drift | Source region shown on the waveform / gradual movement around that region |
| Overlap / Texture | Additional staggered grains per base interval / local variation in timing, source offset and amplitude |
| Sample Release / Level | 0.25–4× global Release / silence through unity (factory) to +8 dB |

Each slot can be loaded, replaced, cancelled or cleared independently. The editor shows the filename and an overview computed from the decoded audio. The project saves file references, a content fingerprint and the frozen context. Keep the recordings with your project. Use the slot chooser to locate a moved file. A missing recording leaves the direct path available.

## Install

Extract the archive for your platform and copy the whole **ElectroBow Granular.vst3** bundle into a VST3 scan directory. Rescan plugins in the DAW. The earlier **ElectroBow.vst3** uses a separate identity and can stay installed for existing sessions.

| Platform | Installation directory | Runtime |
| --- | --- | --- |
| Windows x64 | `C:\Program Files\Common Files\VST3\` | Microsoft Edge WebView2 Evergreen |
| macOS | `~/Library/Audio/Plug-Ins/VST3/` | System WebKit. The universal binary contains arm64 and x86_64 slices. Local and CI builds use ad-hoc signing. |
| Linux x86_64 | `~/.vst3/` | GTK 3, WebKitGTK 4.1 and a graphical session |

## Build

Use CMake 3.22+, Python 3.10+, Node.js 20.19+ or 22.12+, npm, Rust via rustup, and JUCE 9.0.2. Install Xcode Command Line Tools on macOS, Visual Studio's Desktop development with C++ workload on Windows, or GCC/Clang with ALSA, X11, GTK and WebKitGTK development headers on Linux. See the Linux and Windows dependency installation steps in [CI](.github/workflows/ci.yml). Windows builds take the WebView2 SDK location through `--cmake-arg JUCE_WEBVIEW2_PACKAGE_LOCATION=...`.

The setup scripts check the tools, install locked frontend dependencies, enable repository hooks and obtain JUCE. Install the Python hook dependencies from `requirements-dev.txt` and install clang-format before running setup. To use an existing JUCE tree, set `JUCE_PATH` or pass its path to the Python build helper. Run these commands from the granular worktree.

```sh
# macOS / Linux
./setup.sh
python3 build.py --config Debug --build-dir build/granular-debug
python3 build.py --config Release --build-dir build/granular-release
python3 run_tests.py --build-dir build/granular-release --no-build

# Universal macOS
rustup target add aarch64-apple-darwin x86_64-apple-darwin
python3 build.py --config Release --build-dir build/universal --cmake-arg "CMAKE_OSX_ARCHITECTURES=arm64;x86_64"
python3 tools/ci/package_granular.py macos --build-dir build/universal
```

```bat
rem Windows command prompt
setup.bat
python build.py --config Release --build-dir build/granular-release --cmake-arg "JUCE_WEBVIEW2_PACKAGE_LOCATION=%WEBVIEW2_PACKAGE_LOCATION%"
python run_tests.py --build-dir build/granular-release --no-build
```

The VST3 bundle is under the selected build directory in `ElectroBow_artefacts/<configuration>/VST3/`. Builds never install it into a DAW scan directory. CMake embeds the built React assets and links the Rust library using `cargo build --locked --offline`. Rust alone builds the DSP library.

## Test

```sh
cargo test --locked --offline
cargo fmt --all -- --check
cargo clippy --all-targets --locked --offline -- -D warnings
cd UI
npm ci
npm run typecheck
npm run build
npx playwright install chromium webkit
npm test
cd ..
ctest --test-dir build/granular-release -C Release --output-on-failure
```

On headless Linux prefix the CTest command with `xvfb-run -a dbus-run-session --`. CTest covers the preserved bowed regressions, granular processor and sample loader, native editor open/reopen, and a separate VST3 host. The host restores a two-sample frozen session and writes 24-bit audition WAVs into the build directory's `granular-fixture/`. The unprocessed guitar recordings and their credits are in [the fixture directory](tools/validation/fixtures/acoustic/ATTRIBUTION.md).

The [qualification record](docs/granular/qualification.md) includes timing, memory, recorded-guitar and DAW results.

## Architecture and dependencies

The [engine and state guide](docs/granular/engine.md) describes the grain pool, performance model, Freeze, memory policy and project recall. The [migration record](docs/granular/migration.md) identifies the protected 1.7.2 source and the side-by-side plugin identity. Physical ranges, units, defaults and normalization curves are defined in the [parameter schema](rust/dsp/src/granular/parameters.tsv). Rust owns granular processing. JUCE owns the plugin wrapper, host automation, WAV and MP3 readers and native browser. The React and TypeScript editor uses Tailwind for layout and Vanilla Extract for the ivory faceplate, dial hardware and waveform wells. Its production assets are embedded in the plugin.

JUCE and its bundled codecs and SDK retain the notices in the pinned JUCE checkout. Review its LICENSE.md before redistributing under your chosen JUCE licence. The DSP adds no third-party Cargo dependencies. Frontend versions and dependency licence identifiers are recorded in [the npm lockfile](UI/package-lock.json). Fonts retain their licences in [the asset directory](UI/src/assets/fonts/README.md). STK and aubio are used by the retained regression executables. Their licences accompany the vendored sources.
