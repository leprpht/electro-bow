# Granular audio and project state

## Sources and scheduling

Each slot owns one source, a deterministic random generator, a base event clock, an admission envelope and a pool of 48 grains. A full pool declines new arrivals. Grain Size selects the duration of a window with zero value and slope at either end. A start is clamped so the whole window fits within the source. Short sources shorten the window. One-frame sources use a three-frame window with an endpoint hold.

Density sets the base arrival rate in grains per second at full guitar intensity. Overlap adds up to two evenly staggered companions per interval. Position chooses a normalized source region. Drift gradually moves its center. Texture varies event timing, amplitude and local placement around that center. Once launched, a grain advances by source sample rate divided by host sample rate. Equal-rate reads stay integral. Other rates use a shared, immutable 32-tap polyphase filter bank constructed outside the callback. Neither the guitar note nor either random generator controls that increment.

The higher absolute input channel feeds a peak follower and a slower baseline for measuring a new attack. Sensitivity sets a hysteretic activity threshold. Dynamics changes the weight of guitar amplitude and Attack Response changes the accent from transients. Attack sets the rise time toward the playing target and Sustain sets the maintained generation intensity. Persistence holds that intensity after activity falls. Global Release then decreases new grain admissions. Each slot scales this time by 0.25–4×. Tail decays contributions from grains in release until their windows end.

Freeze captures a generation strength and two normalized source anchors. Engaging it in silence sets a playable minimum strength. The base anchors stay fixed while Texture continues to vary local starts. An empty slot produces silence. Replacing a source during Freeze maps its captured anchor onto the new recording. Releasing Freeze restores guitar-controlled scheduling and the held or release state appropriate to the current input. The host sees an infinite tail during Freeze and a conservative 30-second ceiling otherwise. Suspension by the host stops processing.

The two grain sums are normalized for overlap before being added to the dry input. The stereo-linked headroom control attenuates only the wet contribution when adding it would exceed full scale. Its gain recovers over 35 ms. This leaves ordinary guitar transients, stereo separation and dry-only over-range samples intact. Mono output folds stereo source contributions into the single wet channel. Reprepare and bypass retain loaded sources.

## Host contract and automation

The parameter table in `rust/dsp/src/granular/parameters.tsv` supplies stable identifiers, host display names, units, physical bounds, factory values and JUCE skew factors. Rust's build script generates the descriptor table exposed in `electrobow_granular.h`. JUCE registers these descriptors and the browser imports the same source. Host normalization is `((value − minimum) / (maximum − minimum)) ^ skew`. The inverse uses the reciprocal exponent. Level is linear amplitude, with 0% providing silence. Global and sample Release have different units and defaults.

The adapter samples the host parameter values per block and passes physical values to Rust. The control clock is approximately 1 ms and the continuous controls use 9 ms exponential smoothing. Freeze is a discrete parameter. Drag, fine drag, keyboard and default reset use host gestures. The EBG2 stream stores physical values in stable descriptor order. Any change to that order or its meanings requires a state version change and migration.

## Loading, memory and recall

The two cancellable loader workers hash the encoded file, decode 8/16/24/32-bit WAV or MP3 through JUCE, write directly into Rust-owned float planes, and tally up to 256 waveform peak bins. Readers accept mono and stereo. Persistent sample storage costs about four bytes per frame per channel. A five-minute stereo track at 48 kHz occupies approximately 110 MiB. A shared admission budget limits decoded audio, including pending and retiring recordings, to one quarter of installed RAM per loaded plugin binary. An unsuccessful replacement leaves the current sample playable. This design trades memory for deterministic random access; grain rendering reads only the decoded resident buffers.

The worker publishes a completed immutable source via an atomic ownership exchange. At a processing boundary the audio thread stops the old grains, retains a short decaying residual, installs the new handle and returns the displaced handle for worker reclamation. Fixed retirement capacity provides backpressure. Instances join their workers before destroying the engine. Full audio buffers never enter the editor. It requests a small waveform by revision when a source changes.

State starts with EBG2 and a version. The reader validates the complete bounded stream before applying it. It stores both source references, encoded-content fingerprints, format metadata and the bounded Freeze context. The exact ages and random sequence of active grains regenerate. Restore first tries the saved absolute path, then a home-relative location if available. VST3 supplies no universal project-folder path. Locate verifies the fingerprint after a file moves. Clear followed by Load intentionally selects different content. Missing media can be resolved with the editor after the project has started.

The bowed EBOW format and v1.x automation IDs belong to the separate original component. Installing both VST3s lets the host select the matching product for each session.
