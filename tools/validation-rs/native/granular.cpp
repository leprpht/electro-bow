// Independent host exercising the VST3 bundle, including worker-loaded sample state.
#include <juce_audio_formats/juce_audio_formats.h>
#include <juce_audio_processors_headless/juce_audio_processors_headless.h>

#include <chrono>
#include <iostream>
#include <stdexcept>
#include <vector>

namespace {
void require(bool ok, const char* message) {
    if (!ok)
        throw std::runtime_error(message);
}

juce::AudioProcessorParameter& parameter(juce::AudioProcessor& plugin, const juce::String& name) {
    for (auto* p : plugin.getParameters())
        if (p->getName(64) == name)
            return *p;
    throw std::runtime_error("Missing host parameter: " + name.toStdString());
}

void prepare(juce::AudioPluginInstance& plugin, double rate, int block) {
    plugin.setRateAndBufferSizeDetails(rate, block);
    plugin.prepareToPlay(rate, block);
    require(plugin.getLatencySamples() == 0, "Dry guitar has unexpected latency");
}

void awaitFrozenAudio(juce::AudioPluginInstance& plugin) {
    juce::AudioBuffer<float> block(2, 128);
    juce::MidiBuffer midi;
    for (int i = 0; i < 3000; ++i) {
        block.clear();
        plugin.processBlock(block, midi);
        if (block.getMagnitude(0, 128) > 0.0001f)
            return;
        if (i % 4 == 0)
            juce::Thread::sleep(4);
    }
    throw std::runtime_error("Frozen session produced no audio after sample restoration");
}

void benchmark(juce::AudioPluginInstance& plugin, int rate, int blockSize, bool dense) {
    plugin.releaseResources();
    prepare(plugin, rate, blockSize);
    for (auto slot : {"A ", "B "}) {
        for (auto control : {"Density", "Overlap", "Grain Size"})
            parameter(plugin, juce::String(slot) + control)
                .setValueNotifyingHost(dense ? 1.f : 0.1f);
    }
    juce::AudioBuffer<float> block(2, blockSize);
    juce::MidiBuffer midi;
    std::vector<double> times;
    const int blocks = std::max(1000, rate * 4 / blockSize);
    for (int i = -rate / blockSize; i < blocks; ++i) {
        block.clear();
        if (i % 8 == 0)
            parameter(plugin, "A Texture").setValueNotifyingHost((i & 8) ? 0.2f : 0.7f);
        const auto start = std::chrono::steady_clock::now();
        plugin.processBlock(block, midi);
        const auto end = std::chrono::steady_clock::now();
        if (i >= 0)
            times.push_back(std::chrono::duration<double, std::micro>(end - start).count());
        for (int ch = 0; ch < 2; ++ch)
            for (int frame = 0; frame < blockSize; ++frame)
                require(std::isfinite(block.getSample(ch, frame)), "Nonfinite benchmark output");
    }
    std::sort(times.begin(), times.end());
    std::cout << "stereo frozen, rate=" << rate << ", block=" << blockSize
              << ", density=" << (dense ? "high" : "low")
              << ", p99_us=" << times[99 * times.size() / 100] << ", max_us=" << times.back()
              << ", budget_us=" << 1.e6 * blockSize / rate << "\n";
}

void renderGuitar(juce::AudioPluginInstance& plugin, const juce::File& source,
                  const juce::File& destination) {
    juce::WavAudioFormat wav;
    std::unique_ptr<juce::AudioFormatReader> reader(
        wav.createReaderFor(source.createInputStream().release(), true));
    require(reader != nullptr, "Could not read guitar fixture");
    const int frames = static_cast<int>(reader->lengthInSamples);
    juce::AudioBuffer<float> dry(2, frames);
    require(reader->read(&dry, 0, frames, 0, true, true), "Could not decode guitar fixture");
    plugin.releaseResources();
    prepare(plugin, reader->sampleRate, 127);
    parameter(plugin, "Freeze").setValueNotifyingHost(0.f);
    // Let Freeze release completely before the first DI sample.
    juce::AudioBuffer<float> silence(2, 127);
    juce::MidiBuffer midi;
    for (int i = 0; i < 8 * reader->sampleRate / 127; ++i) {
        silence.clear();
        plugin.processBlock(silence, midi);
    }
    juce::AudioBuffer<float> output(2, frames + static_cast<int>(reader->sampleRate));
    output.clear();
    for (int ch = 0; ch < 2; ++ch)
        output.copyFrom(ch, 0, dry, ch, 0, frames);
    for (int pos = 0; pos < output.getNumSamples(); pos += 127) {
        juce::AudioBuffer<float> view(output.getArrayOfWritePointers(), 2, pos,
                                      std::min(127, output.getNumSamples() - pos));
        plugin.processBlock(view, midi);
    }
    double wetEnergy = 0.;
    for (int i = 0; i < output.getNumSamples(); ++i) {
        const double wet = output.getSample(0, i) - (i < frames ? dry.getSample(0, i) : 0.f);
        wetEnergy += wet * wet;
    }
    require(std::isfinite(wetEnergy) && wetEnergy > 1e-5, "Guitar failed to excite loaded grains");
    std::unique_ptr<juce::OutputStream> file = destination.createOutputStream();
    require(file != nullptr && file->setPosition(0), "Cannot create audition WAV");
    const auto options = juce::AudioFormatWriterOptions()
                             .withSampleRate(reader->sampleRate)
                             .withNumChannels(2)
                             .withBitsPerSample(24);
    auto writer = wav.createWriterFor(file, options);
    require(writer && writer->writeFromAudioSampleBuffer(output, 0, output.getNumSamples()),
            "Cannot write audition WAV");
    std::cout << source.getFileName()
              << " wet RMS=" << std::sqrt(wetEnergy / output.getNumSamples()) << "\n";
}

void check(const juce::File& bundle, const juce::File& frozen, const juce::File& recordings) {
    juce::VST3PluginFormatHeadless format;
    juce::OwnedArray<juce::PluginDescription> types;
    format.findAllTypesForFile(types, bundle.getFullPathName());
    require(types.size() == 1 && types[0]->name == "ElectroBow Granular" &&
                types[0]->manufacturerName == "Unholy People" &&
                types[0]->version == ELECTROBOW_PACKAGE_VERSION && !types[0]->isInstrument,
            "Unexpected VST3 identity or category");
    auto instance = [&]() {
        auto p = format.createInstanceFromDescription(*types[0], 48000., 128);
        require(p != nullptr, "VST3 instantiation failed");
        prepare(*p, 48000., 128);
        return p;
    };
    auto first = instance();
    juce::AudioBuffer<float> dry(2, 128);
    for (int i = 0; i < 128; ++i) {
        dry.setSample(0, i, i / 256.f);
        dry.setSample(1, i, -i / 512.f);
    }
    juce::MidiBuffer midi;
    first->processBlock(dry, midi);
    for (int i = 0; i < 128; ++i)
        require(dry.getSample(0, i) == i / 256.f && dry.getSample(1, i) == -i / 512.f,
                "Dry stereo differs");
    juce::MemoryBlock raw, state;
    require(frozen.loadFileAsData(raw), "Missing frozen native-state fixture");
    juce::XmlElement hostState("VST3PluginState");
    hostState.createNewChildElement("IComponent")->addTextElement(raw.toBase64Encoding());
    juce::AudioProcessor::copyXmlToBinary(hostState, state);
    first->setStateInformation(state.getData(), static_cast<int>(state.getSize()));
    awaitFrozenAudio(*first);
    juce::MemoryBlock recalled;
    first->getStateInformation(recalled);
    auto second = instance();
    second->setStateInformation(recalled.getData(), static_cast<int>(recalled.getSize()));
    awaitFrozenAudio(*second);
    for (auto name :
         {"techs-P1-PalmMute", "techs-P1-Bendings", "techs-P1-Vibrato", "fsbs-E2_s1_01"}) {
        const juce::String stem(name);
        renderGuitar(*second, recordings.getChildFile(stem + ".wav"),
                     frozen.getSiblingFile(stem + "-granular.wav"));
    }
    for (int rate : {44100, 48000, 96000})
        for (int block : {64, 512})
            for (bool dense : {false, true})
                benchmark(*first, rate, block, dense);
    first->releaseResources();
    second->releaseResources();
}
} // namespace

int main(int argc, char** argv) {
    try {
        juce::ScopedJuceInitialiser_GUI initialise;
        require(argc == 4, "Expected bundle, frozen.state, recordings");
        check(juce::File(argv[1]), juce::File(argv[2]), juce::File(argv[3]));
        return 0;
    } catch (const std::exception& e) {
        std::cerr << e.what() << "\n";
        return 1;
    }
}
