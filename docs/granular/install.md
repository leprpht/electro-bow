# Installing ElectroBow Granular

Extract the archive for your operating system. Copy the entire **ElectroBow Granular.vst3** bundle into your DAW's VST3 scan directory.

| Platform | Usual location |
| --- | --- |
| Windows x64 | `C:\Program Files\Common Files\VST3` |
| macOS, Apple Silicon or Intel | `~/Library/Audio/Plug-Ins/VST3` |
| Linux | `~/.vst3` |

Rescan the directory in your DAW. Insert **ElectroBow Granular** by **Unholy People** on a mono or stereo audio track, choose a WAV or MP3 in either sample slot, and play guitar through the track. Use Freeze to keep the current texture sounding while the input is silent.

Keep the original **ElectroBow.vst3** for projects using the bowed 1.x effect. The two products have independent host identities. Keep the sample files with your session. Locate a moved file through the affected slot's chooser.

Windows uses the WebView2 Evergreen Runtime. The macOS universal bundle uses system WebKit and is ad-hoc signed. Linux uses WebKitGTK 4.1 and GTK 3. Source, build instructions and the test suite are in the [ElectroBow repository](https://github.com/leprpht/electro-bow/tree/feature/granular-v2). Third-party notices accompany the binary in the Notices folder.
