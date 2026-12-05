#pragma once

// Opt-in diagnostics on the editor/message thread. Native timestamps share JUCE's
// monotonic clock with the smoke host. Never subtract a JS timestamp from these.
#ifdef ELECTROBOW_PROFILE_EDITOR
#include <iostream>
#include <juce_core/juce_core.h>
inline void editorProfileMark(const char* stage) {
    std::clog << "editor-stage " << stage << " "
              << juce::String(juce::Time::getMillisecondCounterHiRes(), 3) << '\n';
}
// Only UI readers touch these message-thread maxima. Updating them under the
// acquired mutex avoids I/O there. The editor prints them during teardown.
inline thread_local double editorMetadataWaitMs = 0, editorWaveformWaitMs = 0;
inline void editorProfileWait(double start, double& maximum) {
    maximum = std::max(maximum, juce::Time::getMillisecondCounterHiRes() - start);
}

// These probes are called only by UI metadata/waveform readers and native edit
// callbacks. Report the first sample and new maxima to keep I/O off hot paths.
inline void editorProfileDuration(const char* operation, double start, double& maximum) {
    const auto elapsed = juce::Time::getMillisecondCounterHiRes() - start;
    if (elapsed > maximum) {
        maximum = elapsed;
        std::clog << "editor-max-ms " << operation << " " << elapsed << '\n';
    }
}
#else
inline void editorProfileMark(const char*) {}
#endif
