#include "../Source/PluginProcessor.h"

#include <chrono>
#include <cmath>
#include <iostream>
#include <stdexcept>
#include <thread>

namespace {
void require(bool ok, const char* message) {
    if (!ok)
        throw std::runtime_error(message);
}

juce::String status(const ElectroBowAudioProcessor& p, int index) {
    return p.getUiState()["samples"][index]["status"].toString();
}
void waitFor(const ElectroBowAudioProcessor& p, int index, const char* expected) {
    const auto deadline = std::chrono::steady_clock::now() + std::chrono::seconds(15);
    while (status(p, index) != expected && std::chrono::steady_clock::now() < deadline)
        std::this_thread::sleep_for(std::chrono::milliseconds(2));
    if (status(p, index) != expected)
        throw std::runtime_error(
            juce::JSON::toString(p.getUiState()["samples"][index]).toStdString());
}

// Write an original 24-bit mono WAV at 32 kHz. Source and host rates intentionally differ.
void writeWave(const juce::File& target, int seconds) {
    juce::MemoryBlock bytes;
    {
        juce::MemoryOutputStream out(bytes, false);
        const int frames = seconds * 32000;
        const int length = frames * 3;
        out.write("RIFF", 4);
        out.writeInt(length + 36);
        out.write("WAVEfmt ", 8);
        out.writeInt(16);
        out.writeShort(1);
        out.writeShort(1);
        out.writeInt(32000);
        out.writeInt(32000 * 3);
        out.writeShort(3);
        out.writeShort(24);
        out.write("data", 4);
        out.writeInt(length);
        for (int i = 0; i < frames; ++i) {
            const auto v = static_cast<uint32_t>(static_cast<int>(
                3000000 * std::sin(i * (2 * juce::MathConstants<double>::pi * 196 / 32000))));
            out.writeByte(static_cast<char>(v));
            out.writeByte(static_cast<char>(v >> 8));
            out.writeByte(static_cast<char>(v >> 16));
        }
    }
    require(target.replaceWithData(bytes.getData(), bytes.getSize()), "WAV fixture");
}

// Exercise tiny buffers and the common PCM representations with the JUCE writer.
void checkShortWaveFormats(ElectroBowAudioProcessor& processor, const juce::File& dir) {
    for (const int width : {8, 16, 24, 32}) {
        const auto file = dir.getChildFile("short-" + juce::String(width) + ".wav");
        std::unique_ptr<juce::OutputStream> stream = file.createOutputStream();
        const auto format = width == 32
                                ? juce::AudioFormatWriterOptions::SampleFormat::floatingPoint
                                : juce::AudioFormatWriterOptions::SampleFormat::integral;
        const auto options = juce::AudioFormatWriterOptions{}
                                 .withBitsPerSample(width)
                                 .withSampleRate(44100)
                                 .withNumChannels(1)
                                 .withSampleFormat(format);
        auto writer = juce::WavAudioFormat{}.createWriterFor(stream, options);
        require(writer != nullptr, "create short PCM fixture");
        juce::AudioBuffer<float> shortAudio(1, 3);
        shortAudio.setSample(0, 0, 0);
        shortAudio.setSample(0, 1, -0.75f);
        shortAudio.setSample(0, 2, 0.25f);
        require(writer->writeFromAudioSampleBuffer(shortAudio, 0, 3), "write short PCM fixture");
        writer.reset();
        processor.sampleSlots().select(0, file);
        waitFor(processor, 0, "ready");
        const auto revision = static_cast<int>(processor.getUiState()["samples"][0]["revision"]);
        const auto peaks = processor.sampleSlots().waveform(0, revision);
        require(peaks.size() == 3 && std::abs(static_cast<float>(peaks[1]) - 0.75f) < 0.01f,
                "three-frame waveform and decoded peak");
    }
}
float render(ElectroBowAudioProcessor& p, float input, bool bypass = false) {
    juce::MidiBuffer midi;
    juce::AudioBuffer<float> b(2, 513);
    float peak = 0;
    for (int k = 0; k < 48; ++k) {
        for (int c = 0; c < 2; ++c) {
            std::fill_n(b.getWritePointer(c), b.getNumSamples(), c == 0 ? input : -input);
        }
        if (bypass)
            p.processBlockBypassed(b, midi);
        else
            p.processBlock(b, midi);
        for (int i = 0; i < b.getNumSamples(); ++i)
            for (int c = 0; c < 2; ++c) {
                const float v = b.getSample(c, i);
                require(std::isfinite(v), "non-finite host output");
                if (bypass && k > 1)
                    require(juce::exactlyEqual(v, c == 0 ? input : -input), "bypass dry equality");
                peak = std::max(peak, std::abs(v - (c == 0 ? input : -input)));
            }
    }
    return peak;
}

int exercise(const juce::File& directory, bool writeFixture) {
    require(directory.createDirectory().wasOk(), "fixture directory");
    const auto wav = directory.getChildFile(juce::String::fromUTF8("Guitare écho.wav"));
    const auto mp3 = directory.getChildFile("Stereo B.mp3");
    writeWave(wav, 3);
    // Original one-second stereo sines at 220 and 330 Hz, encoded with LAME VBR quality 4.
    const auto source =
        juce::File(__FILE__).getSiblingFile("fixtures").getChildFile("granular-tones-vbr.mp3");
    require(source.copyFileTo(mp3), "copy original VBR MP3 fixture");

    ElectroBowAudioProcessor p;
    p.setRateAndBufferSizeDetails(48000, 127);
    p.prepareToPlay(48000, 127);
    require(p.getParameters().size() == 25 && p.getLatencySamples() == 0,
            "registered controls and latency");
    require(juce::exactlyEqual(render(p, 0.13f), 0.0f), "dry stereo passthrough before import");

    p.sampleSlots().select(0, wav);
    p.sampleSlots().select(1, mp3);
    waitFor(p, 0, "ready");
    waitFor(p, 1, "ready");
    for (int index = 0; index < 2; ++index) {
        const auto info = p.getUiState()["samples"][index];
        if (index == 1) {
            require(static_cast<double>(info["frames"]) >= 44100 &&
                        static_cast<double>(info["frames"]) < 48000,
                    "VBR import preserves the full one-second recording");
        }
        require(static_cast<int>(info["channels"]) == index + 1,
                "mono WAV and stereo MP3 metadata");
        const auto peaks = p.sampleSlots().waveform(index, static_cast<int>(info["revision"]));
        require(peaks.isArray() && peaks.size() == 256 && static_cast<double>(peaks[200]) > 0.02,
                "waveform from decoded data");
        require(p.sampleSlots().waveform(index, -1).size() == 0, "stale waveform rejected");
    }
    p.setUiParameter("aPosition", 61.0f);
    p.setUiParameter("bPosition", 22.0f);
    require(render(p, 0.2f) > 0.001f, "guitar-driven wet signal");
    p.setUiParameter("gFreeze", 1.0f);
    require(render(p, 0.0f) > 0.001f && std::isinf(p.getTailLengthSeconds()),
            "frozen wet-only signal");
    juce::MemoryBlock state;
    p.getStateInformation(state);
    if (writeFixture) {
        require(directory.getChildFile("frozen.state")
                    .replaceWithData(state.getData(), state.getSize()),
                "write host state fixture");
        return 0;
    }

    // Version 1 saved physical percentages. Recall must retain the old trim
    // even though the new host range has positive gain above unity.
    {
        juce::MemoryBlock legacy = state;
        juce::MemoryOutputStream fields(legacy, true);
        fields.setPosition(4);
        fields.writeInt(1);
        fields.setPosition(8 + 4 * 16);
        fields.writeFloat(65.0f);
        ElectroBowAudioProcessor oldProject;
        oldProject.setStateInformation(legacy.getData(), static_cast<int>(legacy.getSize()));
        const auto params = oldProject.getUiState()["parameters"];
        require(std::abs(static_cast<float>(params["aLevel"]) - 65.0f) < 0.001f &&
                    std::abs(static_cast<float>(params["aPosition"]) - 61.0f) < 0.001f,
                "legacy physical values changed on recall");
    }
    checkShortWaveFormats(p, directory);
    p.sampleSlots().select(0, wav);
    waitFor(p, 0, "ready");

    // Reject invalid state as a unit, including a late/truncated reference field.
    p.setUiParameter("aPosition", 84.0f);
    p.setStateInformation(state.getData(), static_cast<int>(state.getSize()) - 1);
    require(std::abs(static_cast<float>(p.getUiState()["parameters"]["aPosition"]) - 84.0f) <
                0.001f,
            "truncated state changed controls");
    juce::MemoryBlock bad = state;
    std::fill_n(static_cast<char*>(bad.getData()) + 8, 4, static_cast<char>(0xff));
    p.setStateInformation(bad.getData(), static_cast<int>(bad.getSize()));
    require(std::abs(static_cast<float>(p.getUiState()["parameters"]["aPosition"]) - 84.0f) <
                0.001f,
            "NaN state changed controls");

    const auto corrupt = directory.getChildFile("corrupt.wav");
    require(corrupt.replaceWithText("not audio"), "corrupt fixture");
    p.sampleSlots().select(0, corrupt);
    waitFor(p, 0, "error");
    require(p.sampleSlots().reference(0).path == wav.getFullPathName(),
            "failed replacement lost good sample");
    p.releaseResources();
    p.prepareToPlay(96000, 32);
    require(render(p, 0.0f) > 0.001f, "reprepare lost frozen sample");
    render(p, 0.2f, true);
    const auto moved = directory.getChildFile("moved.wav");
    require(wav.moveFileTo(moved), "move fixture");
    ElectroBowAudioProcessor restored;
    restored.setStateInformation(state.getData(), static_cast<int>(state.getSize()));
    waitFor(restored, 0, "missing");
    waitFor(restored, 1, "ready");
    require(restored.sampleSlots().reference(0).path == wav.getFullPathName(),
            "missing sample lost reference");
    restored.sampleSlots().select(0, corrupt);
    waitFor(restored, 0, "missing");
    require(restored.getUiState()["samples"][0]["error"].toString().contains("differs"),
            "wrong file accepted for relink");
    restored.sampleSlots().select(0, moved);
    waitFor(restored, 0, "ready");
    restored.prepareToPlay(44100, 64);
    require(render(restored, 0.0f) > 0.001f, "restored frozen context with silent guitar");
    require(std::abs(static_cast<float>(restored.getUiState()["parameters"]["aPosition"]) - 61.0f) <
                0.001f,
            "restored position");

    {
        ElectroBowAudioProcessor fresh;
        fresh.setUiParameter("aPosition", 89);
        fresh.setUiParameter("gFreeze", 1);
        juce::MemoryBlock beforePlayback;
        fresh.getStateInformation(beforePlayback);
        p.setStateInformation(beforePlayback.getData(), static_cast<int>(beforePlayback.getSize()));
        render(p, 0);
        juce::MemoryBlock recaptured;
        p.getStateInformation(recaptured);
        juce::MemoryInputStream stateReader(recaptured, false);
        stateReader.setPosition(8 + 4 * (EB_GRANULAR_PARAM_COUNT + 1));
        require(std::abs(stateReader.readFloat() - 0.89f) < 0.001f,
                "uncaptured frozen preset reused stale anchor");
    }
    const auto longWav = directory.getChildFile("long.wav");
    writeWave(longWav, 93);
    restored.sampleSlots().select(0, longWav);
    restored.sampleSlots().cancel(0);
    require(status(restored, 0) == "ready" &&
                restored.sampleSlots().reference(0).path == moved.getFullPathName(),
            "cancel retained previous sample");
    restored.sampleSlots().select(1, longWav);
    waitFor(restored, 1, "ready");
    require(restored.sampleSlots().reference(1).frames == 93 * 32000, "long sample truncated");
    // Process through independent replacement/clear activity and destroy with an outstanding job.
    std::thread audio([&restored] {
        for (int block = 0; block < 4; ++block)
            render(restored, 0.03f);
    });
    for (int i = 0; i < 10; ++i) {
        restored.sampleSlots().select(1, i % 2 == 0 ? mp3 : moved);
        waitFor(restored, 1, "ready");
        restored.sampleSlots().clear(1);
    }
    audio.join();
    restored.sampleSlots().select(1, longWav);
    return 0;
}
} // namespace

int main(int argc, char** argv) {
    juce::ScopedJuceInitialiser_GUI juceLifetime;
    try {
        if (argc == 3 && juce::String(argv[1]) == "--fixture")
            return exercise(juce::File::getCurrentWorkingDirectory().getChildFile(
                                juce::String::fromUTF8(argv[2])),
                            true);
        juce::TemporaryFile directory;
        const auto result = exercise(directory.getFile(), false);
        directory.getFile().deleteRecursively();
        std::cout << "Granular processor, decoder, lifetime and state checks passed.\n";
        return result;
    } catch (const std::exception& e) {
        std::cerr << "Granular integration failed: " << e.what() << '\n';
        return 1;
    }
}
