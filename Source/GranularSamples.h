#pragma once

#include <array>
#include <electrobow_granular.h>
#include <functional>
#include <juce_audio_formats/juce_audio_formats.h>
#include <juce_events/juce_events.h>
#include <memory>

// Persist references independently of the editor and decoder lifetime.
struct SampleReference {
    juce::String path, homeRelative, fingerprint;
    juce::int64 frames = 0;
    double rate = 0;
    int channels = 0;
};

class GranularSamples {
  public:
    explicit GranularSamples(std::function<void()> stateChanged);
    ~GranularSamples();

    void select(int slot, const juce::File& file);
    void cancel(int slot);
    void clear(int slot);
    void restore(int slot, const SampleReference&);
    SampleReference reference(int slot) const;
    // A bounded copy of published metadata. The message thread serializes it
    // after releasing the decoder's slot mutex.
    struct Metadata {
        juce::String name, status, error;
        float progress;
        int revision;
        juce::int64 frames;
        double sampleRate;
        int channels;
        bool operator==(const Metadata&) const;
        juce::var toVar() const;
    };
    Metadata metadata(int slot) const;
    juce::var waveform(int slot, int revision) const;
    // Serialized with engine lifecycle; only atomic ownership exchanges here.
    void applyPending(EbGranular* engine) noexcept;

  private:
    struct Slot;
    juce::LockingAsyncUpdater notifyHost;
    std::array<std::unique_ptr<Slot>, 2> slots;
};
