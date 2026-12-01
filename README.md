# ElectroBow

ElectroBow is a source-driven, polyphonic bowed guitar effect for mono and stereo VST3 tracks. Play into it with an ordinary guitar pickup. Attack softens the first pick and can swell again as fresh energy enters a ringing phrase, and Bow Character extends the decay and brings out bow-like texture in the vibrating strings. Chords, slides, bends and vibrato pass through one continuous audio path with zero added fixed latency. The factory setting uses a 50 ms swell and half Bow Character. [1.7.2 listening comparisons and engineering measurements](docs/implementation/status/ELECTROBOW_1_7_2_RELEASE_READINESS.md)

## Requirements

- CMake 3.22 or newer
- Python 3.10 or newer (build helper and development hooks)
- A JUCE source checkout (JUCE is not bundled with this repository)
- A C++17 compiler
- Rust via [rustup](https://rustup.rs/); `rust-toolchain.toml` pins the compiler,
  rustfmt, and Clippy versions
- Node.js 20 or newer and npm (used to build the embedded React UI)

On Windows, install Visual Studio with the **Desktop development with C++** workload. On macOS, install Xcode or the Xcode Command Line Tools. On Linux, install GCC or Clang and the usual build tools for your distribution.

## Build

To prepare a new checkout, install the required developer dependencies and enable
the repository hooks with the setup script. Install rustup first and ensure
Cargo is on your PATH (`. "$HOME/.cargo/env"` on macOS/Linux after installation).
Run `rustup show` from this checkout to install the pinned toolchain:

```sh
rustup show
```

Then run:

```sh
./setup.sh                 # macOS/Linux
setup.bat                  # Windows Command Prompt
```

Install the [pre-commit framework](https://pre-commit.com/) as described under
[Development tools](#development-tools) before running setup.

The scripts verify Git, Node.js/npm, Python, pre-commit, CMake, a C++ compiler, Rust, and
`clang-format`; download JUCE 9.0.2 into `JUCE/` when needed; install the UI
dependencies with `npm ci`; and configure the local Git hooks. They do not pull
or modify repository history. Install platform-specific compiler packages and
the Windows WebView2 SDK separately when your build requires them.

Use the same Python command on Windows, macOS, and Linux. Pass the path to your JUCE checkout the first time:

```sh
python3 build.py "$HOME/path/to/JUCE"
```

The first build installs the frontend dependencies from `UI/package-lock.json` and
builds the TypeScript/React/Tailwind bundle before CMake embeds it in the plugin.
If you configure with CMake directly, run `npm ci && npm run build` from `UI/`
first.

On Windows, use `python` instead of `python3` if that is the command available on your system. The script configures the project automatically when needed and builds the `Release` configuration. Subsequent builds need no JUCE argument because the path is stored in the CMake build directory:

```sh
python3 build.py       # macOS/Linux
python build.py        # Windows
```

If a JUCE checkout is placed in a `JUCE/` folder beside the project, `build.py` detects it automatically. You can also set `JUCE_PATH` once instead of passing it as an argument:

```sh
export JUCE_PATH=/path/to/JUCE       # macOS/Linux
set JUCE_PATH=C:\path\to\JUCE       # Windows Command Prompt
```

For direct CMake use, the equivalent commands are:

```sh
cmake -S . -B build -DJUCE_PATH=/path/to/JUCE
cmake --build build --config Release
```

CMake builds the Rust DSP static library automatically with Cargo, then links it
into the plugin. There is no Rust runtime DLL to install. Debug configurations
use Cargo's dev profile; other configurations use its release profile. The DSP
crate has no third-party dependencies, and Cargo builds use `--locked --offline`
after the toolchain/target components are installed.

For universal macOS builds, install both Rust targets first:

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
python3 build.py --cmake-arg "CMAKE_OSX_ARCHITECTURES=arm64;x86_64"
```

CMake builds each Rust architecture and combines the archives with `lipo`.
Windows uses MSVC; Linux uses the native GNU target. The final macOS bundle is
ad-hoc signed and verified after manifest generation.

The generated VST3 plugin is placed under `build/ElectroBow_artefacts/Release/VST3/` (the exact bundle/file layout varies slightly by platform).
The Windows release is a VST3 package, not a VST2 `.dll`: after extracting
`ElectroBow-vst3-windows.zip`, copy the included `ElectroBow.vst3` folder to a
VST3 scan location such as `C:\Program Files\Common Files\VST3`, then rescan
plugins in the DAW.

The Windows UI requires the [Microsoft Edge WebView2 Evergreen Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/).
Install or repair it and restart the DAW if ElectroBow reports that WebView2 could
not start. The WebView2 loader is linked into the plugin, so no separate
`WebView2Loader.dll` is needed. Browser data is stored in
`%LOCALAPPDATA%\ElectroBow\WebView2`, which must be writable by the current user.
macOS uses the system WebKit browser and does not require WebView2.

The release workflow builds the macOS plugin as a universal binary for both Apple Silicon (`arm64`) and Intel (`x86_64`) Macs. Local builds use all available CPU cores through CMake's parallel build mode.

## Tests

CTest runs the Rust unit tests as well as the C++ integration suites. Rust tests
check FFI validation, lifecycle behavior, and zero heap operations during DSP.
The integration suite compares all Rust band samples against a frozen C++ test
reference and covers filter-bank reconstruction, phase/response,
transients, stereo isolation, variable buffers, and processor integration. Retained
component tests also cover generated monophonic and polyphonic signals, including
isolated voice buffers, guitar-like harmonics, weak fundamentals, continuous pitch bends, and
noise rejection:

```sh
ctest --test-dir build --build-config Release --output-on-failure
```

For a convenient configure/build/run workflow, use the Python test wrapper:

```sh
python3 run_tests.py /path/to/JUCE
python3 run_tests.py                 # reuse the configured build directory
python3 run_tests.py --verbose       # show detailed CTest output
python3 run_tests.py --list          # list tests without running them
```

On Windows, use `python run_tests.py`. The wrapper builds the filter-bank and pitch detector tests
and, on Windows/macOS, `ElectroBowEditorSmokeTests` before invoking CTest. The
editor test requires a desktop session and opens the production editor twice,
checking that the embedded React UI, CSS and native state bridge load correctly.
Use `--reconfigure`
after changing CMake options, or `--no-build` to run an already-built test binary.

Standalone Rust checks are also available:

```sh
cargo test --locked --offline
cargo fmt --all -- --check
cargo clippy --all-targets --locked --offline -- -D warnings
```

GitHub Actions runs the build and tests on every push and pull request for Windows, macOS, and Linux. Release builds run the same tests before packaging. CMake build directories are cached when the platform, JUCE version, and source inputs match.

## VS Code

Install the **CMake Tools** and **C/C++** extensions, then configure the project once so CMake generates `build/compile_commands.json`:

```sh
python3 build.py /path/to/JUCE
```

The repository includes VS Code settings that use this compilation database, providing the JUCE and aubio include paths for IntelliSense. If diagnostics remain after configuring, run **CMake: Delete Cache and Reconfigure** and reload the editor window.

Visual Studio is only used as the compiler/generator on Windows; no solution file is required or checked into the repository. CMake will select an appropriate native generator unless one is specified explicitly.

## Project layout

- `Source/PluginProcessor.*` registers host parameters, restores sessions, and bridges the editor and the Rust audio path.
- `Source/PluginEditor.*` hosts JUCE's WebView and serves the embedded frontend assets.
- `UI/` contains the TypeScript/React/Tailwind frontend. Its production bundle is generated in
  `UI/dist/` and embedded into the VST3 during the CMake build.
- `rust/dsp/src/instrument/` owns the six-control stream and isolates the archived physical engine.
- `rust/dsp/src/effect/` implements the per-band articulation, sustain and coloration in ElectroBow Direct.
- `Source/FilterBank.h` adapts the legacy filter-bank API for its reference tests.
- `cmake/RustDsp.cmake` integrates Cargo, native linking, and universal builds.
- `Source/PitchDetector.h` contains the retained aubio-based pitch detector.
- `ThirdParty/` contains the vendored aubio and STK sources used by the legacy component tests.
- `CMakeLists.txt` defines the platform-independent build.

The vendored dependencies retain their upstream licenses in `ThirdParty/aubio-src/COPYING` and `ThirdParty/stk/LICENSE`.

The production DSP lives in `rust/dsp/`. The older C++ pitch and voice
components are built only for their regression tests.

## Instrument interface

The six faceplate dials support host automation. New instances open with all pointers at noon.

| Dial | Audio response |
| --- | --- |
| Attack | Sets the rise time of the first attack and local repicks. Zero passes the original articulation. The range is 0–500 ms and the default is 50 ms. |
| Bow Character | Blends the shaped guitar with its sustained, colored waveform. Full depth still processes every string in the input. |
| Out | Trims the result before stereo-linked peak protection. Full left mutes, noon is unity, and full right adds 6.02 dB. |
| Noise | Adds upper-string detail and a quiet, filtered friction texture driven by the strings. |
| Saturation | Rounds low and low-mid waveform peaks for harmonic color. |
| Spectral Movement | Sets how strongly the tonal balance and short resonances follow changes in string brightness. |

Drag vertically to turn a dial, hold Shift for finer changes, or use the arrow,
Home, and End keys. Hover or focus a dial to read its value in milliseconds,
percent, or dB. Double-click restores its factory setting.

The six faceplate dials keep their VST3 parameter IDs. The plugin reads v1–v5
sessions and restores the surviving dial values into the redesigned instrument.
Sessions predating the texture dials start with the three depths at zero and Out
at unity. The five former host-only parameters, including Sustain, are retired.
Existing sessions use the 1.7.2 articulation when reopened. Host bypass crossfades over 5 ms.

The reference photograph is bundled with the editor for offline use. Each live
dial rotates the corresponding face from the artwork. Dial positions and
display scales live in `UI/src/App.tsx`, and native state synchronization lives
in `UI/src/hooks/usePluginState.ts`.

Preview and browser interaction tests:

```sh
cd UI
npm ci
npm run dev
# In a separate terminal in UI/:
npx playwright install chromium webkit
npm test
npm run format:check
```

The browser suite builds and serves the production bundle, tests Chromium and
WebKit, and writes screenshots under the ignored `UI/test-results/` directory.
The browser tests compare dial alignment and pointer positions to the artwork.
The native smoke test checks the embedded faceplate and exercises all six controls
through the processor on both open and reopen.

## Development tools

The [pre-commit framework](https://pre-commit.com/) manages both Git hook stages
through `.pre-commit-config.yaml`. Before commits it formats staged C/C++ files
with clang-format, Rust files with the pinned rustfmt, and UI files with the
Prettier installed from `UI/package-lock.json`. Vendored files under
`ThirdParty/` are excluded. Install Rust's format component with
`rustup component add rustfmt` and UI dependencies with `npm ci --prefix UI`.

Install LLVM, which provides `clang-format` and `clang-tidy`:

```sh
# macOS
brew install llvm
export PATH="$(brew --prefix llvm)/bin:$PATH"

# Ubuntu/Debian
sudo apt-get install clang-format clang-tidy
```

On Windows, install LLVM with `winget install LLVM.LLVM`, then make sure its `bin` directory is on `PATH`.

Install the framework in a local virtual environment and activate it:

```sh
python3 -m venv .venv
. .venv/bin/activate
python -m pip install -r requirements-dev.txt
```

On Windows Command Prompt, use `python -m venv .venv`, then
`.venv\Scripts\activate.bat` and the same pip command.

Run the setup script or install both hooks from the repository root:

```sh
python tools/install_hooks.py
```

The installer removes the old local `core.hooksPath=.githooks` setting when
present, then installs the framework hooks. Other custom hook paths are left
for pre-commit to report. Keep `.venv` available: generated hooks use its Python.

The installer adapts the framework's generated pre-push launcher to forward
Git's complete ref list through `tools/hooks/pre_push.py`, which runs the
configured pre-push stage using `pre-commit run`. This preserves multi-tag pushes
and tag-only pushes to commits already on the remote; the framework's native
push handler can skip those cases. Use this installer again after changing the
framework version, rather than running `pre-commit install` directly.

When a formatter changes files, the commit stops for review. Stage the resulting
changes and commit again. Partially staged files are handled by the framework;
formatting changes are never automatically staged. To format all tracked files:

```sh
pre-commit run --all-files
```

`clang-tidy` configuration is provided in `.clang-tidy`; run it from a configured
CMake build directory with `compile_commands.json` when doing lint checks.
Release builds do not run linting.

To test hook installation, staged formatting, and tag pushes against disposable
local repositories (no project remote is contacted):

```sh
python -m unittest discover -s tools/hooks/tests -v
```

## Releases

Releases are built automatically by GitHub Actions for Windows, macOS, and Linux. The workflow runs when either a `v1.5.1` or `1.5.1` semantic-version tag is pushed.

Before tagging, update the version in `CMakeLists.txt`, `UI/package.json`, and
the root package entries in `UI/package-lock.json`. Add a dated changelog entry
for the same version and commit these changes. Then create and push an annotated
tag, for example:

```sh
git tag -a v1.5.1 -m "Release v1.5.1"
git push --atomic origin main v1.5.1
```

The pre-push hook checks every tag being created or updated against the
changelog in its tagged commit. It supports annotated and lightweight tags,
multiple tags in a push, and tags pointing to commits already on the remote.
Branch pushes and tag deletions do not require changelog entries, and unrelated
local tags are ignored. Check a specific tag locally with:

```sh
python tools/hooks/check_tag_changelog.py --tag v1.5.1
```

The check reads the changelog from the tagged commit, not your working copy.
The workflow file must also be present in that commit. The workflow can
be started manually from the Actions tab; manual runs build the artifacts but
do not publish a release.

The workflow builds and tests the plugin before packaging one VST3 archive per operating system. Each archive has `ElectroBow.vst3` at its root; on Windows the plugin binary is inside that package at `Contents/x86_64-win/ElectroBow.vst3`. Release notes are created from the matching version section in `CHANGELOG.md`.

Keep the changelog in this strict structure:

```text
## [X.Y.Z] - YYYY-MM-DD

### Added

- Change description.
```

Allowed category headings are `Added`, `Changed`, `Deprecated`, `Removed`, `Fixed`, and `Security`. The release workflow requires the exact version heading and date before publishing.

The reports in `docs/` describe earlier stages of development. To render
current dry/wet comparisons from the recorded guitar fixtures, install the
optional Python packages listed in `tools/render_guitar_comparisons.py` and run
`python tools/render_guitar_comparisons.py /path/to/ElectroBow.vst3 build/guitar-comparisons`.
