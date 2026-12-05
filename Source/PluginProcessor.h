#pragma once

#include "GranularSamples.h"
#include <array>
#include <atomic>
#include <juce_audio_utils/juce_audio_utils.h>
#include <memory>
#include <mutex>

class ElectroBowAudioProcessor final : public juce::AudioProcessor {
  public:
    ElectroBowAudioProcessor();
    ~ElectroBowAudioProcessor() override = default;
    void prepareToPlay(double, int) override;
    void releaseResources() override;
    void reset() override;
    bool isBusesLayoutSupported(const BusesLayout&) const override;
    void processBlock(juce::AudioBuffer<float>&, juce::MidiBuffer&) override;
    void processBlockBypassed(juce::AudioBuffer<float>&, juce::MidiBuffer&) override;
    juce::AudioProcessorEditor* createEditor() override;
    bool hasEditor() const override {
        return true;
    }
    const juce::String getName() const override {
        return JucePlugin_Name;
    }
    bool acceptsMidi() const override {
        return false;
    }
    bool producesMidi() const override {
        return false;
    }
    bool isMidiEffect() const override {
        return false;
    }
    double getTailLengthSeconds() const override;
    int getNumPrograms() override {
        return 1;
    }
    int getCurrentProgram() override {
        return 0;
    }
    void setCurrentProgram(int) override {}
    const juce::String getProgramName(int) override {
        return {};
    }
    void changeProgramName(int, const juce::String&) override {}
    void getStateInformation(juce::MemoryBlock&) override;
    void setStateInformation(const void*, int) override;

    struct UiSnapshot {
        std::array<float, EB_GRANULAR_PARAM_COUNT> parameters;
        std::array<float, 2> centers;
        float level;
        std::array<GranularSamples::Metadata, 2> slots;
        bool operator==(const UiSnapshot&) const;
        juce::var toVar(bool descriptors = false) const;
    };
    UiSnapshot getUiSnapshot() const;
    juce::var getUiState(bool descriptors = false) const;
    void setUiParameter(const juce::String&, float);
    void setUiGesture(const juce::String&, bool);
    void endUiGestures();
    GranularSamples& sampleSlots() {
        return samples;
    }

  private:
    // Atomic snapshots keep host state calls off the engine. A reader attempts
    // once per audio block if a controller is currently updating the context.
    struct Context {
        std::atomic<uint32_t> sequence{0};
        std::array<std::atomic<float>, 3> values{};
        void write(const std::array<float, 3>&);
        bool read(std::array<float, 3>&, uint32_t&) const;
    };
    void render(juce::AudioBuffer<float>&, bool);
    float value(size_t) const;
    std::array<juce::RangedAudioParameter*, EB_GRANULAR_PARAM_COUNT> controls{};
    std::array<bool, EB_GRANULAR_PARAM_COUNT> uiGestures{};
    std::unique_ptr<EbGranular, decltype(&eb_granular_destroy)> engine{nullptr,
                                                                       eb_granular_destroy};
    mutable std::mutex stateMutex;
    Context requested, captured;
    std::array<float, 3> previousCapture{-1.0f, 0.0f, 0.0f};
    std::atomic<uint32_t> consumed{0};
    std::atomic<float> inputLevel{0};
    std::array<std::atomic<float>, 2> readCenters{-1.0f, -1.0f};
    juce::AudioBuffer<float> dryScratch;
    juce::SmoothedValue<float> bypassMix;
    bool prepared = false;
    bool firstBlock = true;
    GranularSamples
        samples; // joins workers and host notifications before destroying processor state
    JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR(ElectroBowAudioProcessor)
};
