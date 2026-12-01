// Host-facing measurement bracket. Rust supplies the workload and scores the records.
#pragma once
#include <chrono>
#include <ctime>
#if defined(__APPLE__)
#include <pthread/qos.h>
#endif

static void measure(juce::AudioPluginInstance& plugin, double rate, int block, int seconds,
                    bool mixed) {
    using Clock = std::chrono::steady_clock;
    auto ns = [] {
        return static_cast<uint64_t>(
            std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now().time_since_epoch())
                .count());
    };
    auto cpu = []() -> uint64_t {
#if defined(CLOCK_THREAD_CPUTIME_ID)
        timespec t{};
        if (clock_gettime(CLOCK_THREAD_CPUTIME_ID, &t) == 0)
            return uint64_t(t.tv_sec) * 1000000000 + uint64_t(t.tv_nsec);
#endif
        return 0;
    };
#if defined(__APPLE__)
    if (pthread_set_qos_class_self_np(QOS_CLASS_USER_INTERACTIVE, 0) != 0)
        throw std::runtime_error("interactive worker QoS");
#endif
    std::vector<float> source;
    std::array<float, 4096> input{};
    while (auto n = std::fread(input.data(), sizeof(float), input.size(), stdin))
        source.insert(source.end(), input.begin(), input.begin() + n);
    const int channels = plugin.getTotalNumInputChannels();
    if (source.empty() || source.size() % channels || std::ferror(stdin))
        throw std::runtime_error("invalid interleaved workload");
    const int partitions[] = {64, 127, 17, 1, 8193};
    juce::AudioBuffer<float> buffer(channels, mixed ? 8193 : block);
    juce::MidiBuffer midi;
    uint64_t frames = 0, index = 0, cursor = 0, resets = 0;
    auto record = [](std::array<uint64_t, 6> words) {
        if (std::fwrite(words.data(), sizeof(words), 1, stdout) != 1)
            throw std::runtime_error("timing output");
    };
    for (int i = 0; i < 257; ++i) {
        auto c = cpu(), t = ns(), end = ns(), ce = cpu();
        record({0, 0, end - t, ce - c, 0, 0});
    }
    for (int i = 0; i < std::ceil(rate / block); ++i) {
        juce::AudioBuffer<float> warm(buffer.getArrayOfWritePointers(), channels, block);
        for (int j = 0; j < block; ++j) {
            for (int ch = 0; ch < channels; ++ch)
                warm.setSample(ch, j, source[cursor++]);
            if (cursor == source.size())
                cursor = 0;
        }
        plugin.processBlock(warm, midi);
    }
    cursor = 0;
    auto start = ns();
    while (ns() - start < uint64_t(seconds) * 1000000000) {
        int n = mixed ? partitions[index++ % 5] : block;
        if (mixed && frames / static_cast<uint64_t>(13 * rate) > resets) {
            plugin.reset();
            ++resets;
        }
        for (int i = 0; i < n; ++i) {
            for (int ch = 0; ch < channels; ++ch)
                buffer.setSample(ch, i, source[cursor++]);
            if (cursor == source.size())
                cursor = 0;
        }
        juce::AudioBuffer<float> view(buffer.getArrayOfWritePointers(), channels, n);
        auto c = cpu(), t = ns();
        plugin.processBlock(view, midi);
        auto end = ns(), ce = cpu();
        float peak = 0.f;
        for (int ch = 0; ch < channels; ++ch)
            for (int i = 0; i < n; ++i) {
                const float x = buffer.getSample(ch, i);
                if (!std::isfinite(x))
                    throw std::runtime_error("nonfinite packaged audio");
                peak = std::max(peak, std::abs(x));
            }
        record({frames, static_cast<uint64_t>(n), end - t, ce - c, std::bit_cast<uint32_t>(peak),
                resets});
        frames += n;
    }
    record({frames, 0, ns() - start, 0, 0, resets});
}
