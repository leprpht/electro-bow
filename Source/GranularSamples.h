#pragma once

#include <array>
#include <electrobow_granular.h>
#include <juce_audio_formats/juce_audio_formats.h>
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
    GranularSamples();
    ~GranularSamples();

    void select(int slot, const juce::File& file);
    void cancel(int slot);
    void clear(int slot);
    void restore(int slot, const SampleReference&);
    SampleReference reference(int slot) const;
    juce::var uiState(int slot) const;
    juce::var waveform(int slot, int revision) const;
    // Serialized with engine lifecycle; only atomic ownership exchanges here.
    void applyPending(EbGranular* engine) noexcept;

  private:
    struct Slot;
    std::array<std::unique_ptr<Slot>, 2> slots;
};
