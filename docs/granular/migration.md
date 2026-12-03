# ElectroBow Granular migration

## Protected source

The original clean main checkout and the local branch `baseline/pre-granular-v1.7.2` point to `efd8bd4b6b60b0217c44f75f7457fa704ce9ea4f`. The shipped bowed release is tagged `v1.7.2`. Granular development uses a sibling worktree on `feature/granular-v2` with its own UI, Cargo and CMake outputs. To rebuild the original, use its existing checkout or run `git worktree add --detach ../electrobow-bowed efd8bd4` and follow that checkout's README.

## Audit and migration decisions

The 1.7.2 VST3 registers six JUCE host parameters and reads EBOW state through version 5. Its callback delegates to the Rust direct-effect ABI. The instrument research implementation, filter bank, C++ reference, recording fixtures and validation workspace have independent regression value. The editor embeds index.html, app.js and app.css in the binary and communicates with React through JUCE native functions and events. CMake builds a locked offline Rust static library per target architecture.

Granular sample generation needs different automation meanings and sample references. A sibling product named **ElectroBow Granular** uses product code **Eg02**, manufacturer **Unholy People**, and its own bundle identifier. Existing hosts can continue loading the ElectroBow 1.x class and EBOW sessions. No installer step replaces ElectroBow.vst3. The four global, four performance and sixteen sample rotary controls take precedence over the extra Tracking knob and duplicate Level knobs pictured in the reference.

Rust owns performance analysis, admission, windowing, source-rate playback, mixing and bounded render state. JUCE owns host automation, file selection, background decoding, project state and the embedded browser. Using the audio readers already distributed with JUCE avoids another codec dependency in the locked Rust build. React owns presentation and interaction. No pitch estimation is needed in the granular signal path.

The release checks exercise the historical sound in its own implementation, the granular processor directly, the embedded editor, and the packaged VST3 through a host. Human listening and actual DAW recall are separate qualification activities.
