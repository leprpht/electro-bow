#include "GranularSamples.h"
#include "EditorProfile.h"

#include <algorithm>
#include <atomic>
#include <chrono>
#include <cmath>
#include <condition_variable>
#include <mutex>
#include <thread>
#include <tuple>

namespace {
constexpr int columns = 256;
constexpr int chunkSize = 16384;
// Budget counts all loaded, decoding and retiring planar audio across instances.
// It scales with physical RAM and permits long tracks without a duration cutoff.
std::atomic<uint64_t> residentBytes{0};

bool reserveBytes(uint64_t bytes) {
    static const auto budget =
        static_cast<uint64_t>(std::max(1, juce::SystemStats::getMemorySizeInMegabytes())) * 1024 *
        1024 / 4;
    auto used = residentBytes.load();
    while (used <= budget && bytes <= budget - used)
        if (residentBytes.compare_exchange_weak(used, used + bytes))
            return true;
    return false;
}

struct Publication {
    // Retired unpublished buffers can await the worker without allocating a queue node.
    Publication* following = nullptr;
    EbSample* sample = nullptr;
    uint64_t bytes = 0;
    ~Publication() {
        eb_sample_destroy(sample);
        residentBytes.fetch_sub(bytes);
    }
};
static_assert(std::atomic<Publication*>::is_always_lock_free);

juce::String portablePath(const juce::File& file) {
    const auto home = juce::File::getSpecialLocation(juce::File::userHomeDirectory);
    return file.isAChildOf(home) ? file.getRelativePathFrom(home).replaceCharacter('\\', '/')
                                 : juce::String();
}

// Never interpret another OS's absolute path as a local relative path.
juce::File resolve(const SampleReference& ref) {
    if (juce::File::isAbsolutePath(ref.path)) {
        const juce::File exact(ref.path);
        if (exact.existsAsFile())
            return exact;
    }
    if (ref.homeRelative.isNotEmpty())
        return juce::File::getSpecialLocation(juce::File::userHomeDirectory)
            .getChildFile(ref.homeRelative);
    return {};
}
} // namespace

struct GranularSamples::Slot {
    mutable std::mutex mutex;
    std::condition_variable wake;
    std::atomic<uint64_t> generation{0};
    std::atomic<bool> stop{false};
    bool queued = false;
    bool userSelection = false;
    juce::LockingAsyncUpdater& notifyHost;
    SampleReference request, saved;
    juce::String name, error, status{"empty"};
    std::array<float, columns> peaks{};
    float progress = 0;
    int revision = 0;
    bool valid = false;
    // A single producer publishes from under mutex. The callback never takes it.
    // Backpressure keeps a displaced handle alive until the worker collects it.
    std::atomic<Publication*> pending{nullptr}, retired{nullptr}, spare{nullptr};
    Publication* discarded = nullptr; // guarded by mutex; destroyed on the worker
    uint64_t activeBytes = 0;
    std::thread worker;

    explicit Slot(juce::LockingAsyncUpdater& updater)
        : notifyHost(updater), worker([this] { run(); }) {}
    void finishWork() {
        {
            std::lock_guard lock(mutex);
            stop.store(true);
        }
        wake.notify_one();
        if (worker.joinable())
            worker.join();
    }
    ~Slot() {
        finishWork();
        delete pending.exchange(nullptr);
        collect();
        // EbGranular owns the currently sounding handle until its destruction.
        residentBytes.fetch_sub(activeBytes);
    }

    void collect() {
        while (discarded != nullptr) {
            auto* next = discarded->following;
            delete discarded;
            discarded = next;
        }
        delete retired.exchange(nullptr);
        delete spare.exchange(nullptr);
    }
    void publish(std::unique_ptr<Publication> next) {
        // Called by both the controller and worker. Unpublished sample storage
        // is reclaimed by the worker even if clear/restore supersedes a load.
        if (auto* previous = pending.exchange(next.release())) {
            if (previous->sample == nullptr) {
                delete previous;
            } else {
                previous->following = discarded;
                discarded = previous;
            }
        }
    }
    void apply(EbGranular* engine, int index) noexcept {
        auto& returned = retired.load() == nullptr ? retired : spare;
        if (returned.load() != nullptr)
            return;
        if (auto* change = pending.exchange(nullptr)) {
            change->sample = eb_granular_swap_sample(engine, index, change->sample);
            std::swap(activeBytes, change->bytes);
            returned.store(change);
        }
    }

    void schedule(SampleReference ref, bool restoring) {
        std::lock_guard lock(mutex);
        ++generation;
        if (restoring) {
            saved = ref;
            publish(std::make_unique<Publication>());
            valid = false;
            peaks.fill(0);
            ++revision;
        }
        if (!restoring && !valid && saved.fingerprint.isNotEmpty())
            ref.fingerprint = saved.fingerprint;
        request = std::move(ref);
        queued = true;
        userSelection = !restoring;
        if (!valid)
            name = request.path.replaceCharacter('\\', '/').fromLastOccurrenceOf("/", false, false);
        error.clear();
        progress = 0;
        status = request.path.isNotEmpty() ? "loading" : "empty";
        wake.notify_one();
    }
    bool cancelled(uint64_t job) const {
        return stop.load() || generation.load() != job;
    }

    void run() {
        while (!stop.load()) {
            SampleReference ref;
            uint64_t job;
            bool edited;
            {
                std::unique_lock lock(mutex);
                wake.wait_for(lock, std::chrono::milliseconds(100),
                              [this] { return queued || stop.load(); });
                collect();
                if (stop.load() || !queued)
                    continue;
                job = generation.load();
                ref = request;
                edited = userSelection;
                queued = false;
            }
            if (ref.path.isEmpty())
                continue;
            try {
                decode(ref, job, edited);
            } catch (const std::bad_alloc&) {
                fail(job, "Not enough memory to import this sample.");
            }
        }
    }

    void fail(uint64_t job, const juce::String& message, bool missing = false) {
        std::lock_guard lock(mutex);
        if (!cancelled(job)) {
            status = missing && !valid ? "missing" : "error";
            error = message;
            progress = 0;
        }
    }

    void decode(const SampleReference& ref, uint64_t job, bool edited) {
        const auto file = resolve(ref);
        if (!file.existsAsFile()) {
            fail(job, "File unavailable. Locate the sample to restore it.", true);
            return;
        }
        if (!file.hasFileExtension("wav;mp3")) {
            fail(job, "Choose a WAV or MP3 audio file.");
            return;
        }
        const auto modified = file.getLastModificationTime();
        const auto length = file.getSize();
        // Full encoded-content fingerprint survives renaming and moving, independent of codec/OS.
        // Inspect the file in cancellable chunks, without duplicating decoded storage.
        juce::FileInputStream bytes(file);
        if (!bytes.openedOk() || length <= 0) {
            fail(job, "Cannot read this file.");
            return;
        }
        std::array<uint8_t, chunkSize> block{};
        uint64_t hash = 14695981039346656037ull;
        for (juce::int64 position = 0; position < length;) {
            if (cancelled(job))
                return;
            const auto count =
                bytes.read(block.data(),
                           static_cast<int>(std::min<juce::int64>(length - position, chunkSize)));
            if (count <= 0) {
                fail(job, "Incomplete audio file.");
                return;
            }
            for (int i = 0; i < count; ++i)
                hash = (hash ^ block[static_cast<size_t>(i)]) * 1099511628211ull;
            position += count;
            // Keep the UI responsive to disk-bound hashing of full recordings.
            if (position == length || (position % (chunkSize * 16)) == 0) {
                std::lock_guard lock(mutex);
                if (!cancelled(job))
                    progress = 0.15f * static_cast<float>(static_cast<double>(position) /
                                                          static_cast<double>(length));
            }
        }
        const auto fingerprint =
            juce::String::toHexString(static_cast<juce::int64>(hash)).paddedLeft('0', 16);
        if (ref.fingerprint.isNotEmpty() && fingerprint != ref.fingerprint) {
            fail(job,
                 "File content differs from the saved sample. Locate the original or clear the "
                 "slot.",
                 true);
            return;
        }
        juce::AudioFormatManager formats;
        formats.registerFormat(new juce::WavAudioFormat(), true);
        formats.registerFormat(new juce::MP3AudioFormat(), false);
        auto reader = std::unique_ptr<juce::AudioFormatReader>(formats.createReaderFor(file));
        if (!reader || reader->lengthInSamples <= 0 || !std::isfinite(reader->sampleRate) ||
            reader->sampleRate <= 0 || reader->numChannels < 1 || reader->numChannels > 2) {
            fail(job, "Could not decode a mono or stereo WAV or MP3.");
            return;
        }
        // The JUCE PCM reader supports these widths in its sample-copy path.
        const auto bits = reader->bitsPerSample;
        if (bits != 8 && bits != 16 && bits != 24 && bits != 32) {
            fail(job, "Unsupported sample bit depth. Use 8, 16, 24 or 32-bit WAV, or MP3.");
            return;
        }
        const int channels = static_cast<int>(reader->numChannels);
        const auto frames = reader->lengthInSamples;
        auto publication = std::make_unique<Publication>();
        const uint64_t frameBytes = sizeof(float) * reader->numChannels;
        if (static_cast<uint64_t>(frames) > SIZE_MAX / frameBytes ||
            !reserveBytes(static_cast<uint64_t>(frames) * frameBytes)) {
            fail(job, "Insufficient resident sample memory. Clear a slot or load a smaller file.");
            return;
        }
        publication->bytes = static_cast<uint64_t>(frames) * frameBytes;
        publication->sample =
            eb_sample_create(reader->sampleRate, static_cast<uint64_t>(frames), channels);
        if (!publication->sample) {
            fail(job, "Could not allocate decoded sample storage.");
            return;
        }
        std::array<float*, 2> planes{};
        for (int ch = 0; ch < channels; ++ch)
            planes[static_cast<size_t>(ch)] = eb_sample_channel(publication->sample, ch);
        const int bins = static_cast<int>(std::min<juce::int64>(frames, columns));
        std::array<float, columns> overview{};
        for (juce::int64 offset = 0; offset < frames;) {
            if (cancelled(job))
                return;
            const int count = static_cast<int>(std::min<juce::int64>(chunkSize, frames - offset));
            std::array<float*, 2> dest{planes[0] + offset,
                                       channels == 2 ? planes[1] + offset : nullptr};
            if (!reader->read(dest.data(), channels, offset, count)) {
                fail(job, "Decoder could not read the complete audio file.");
                return;
            }
            for (int i = 0; i < count; ++i) {
                const auto bin = static_cast<size_t>((offset + i) * bins / frames);
                for (int ch = 0; ch < channels; ++ch) {
                    auto& sample = dest[static_cast<size_t>(ch)][i];
                    if (!std::isfinite(sample))
                        sample = 0;
                    overview[bin] = std::max(overview[bin], std::min(1.0f, std::abs(sample)));
                }
            }
            offset += count;
            std::lock_guard lock(mutex);
            if (!cancelled(job))
                progress = 0.15f + 0.85f * static_cast<float>(static_cast<double>(offset) /
                                                              static_cast<double>(frames));
            collect();
        }
        if (modified != file.getLastModificationTime() || length != file.getSize()) {
            fail(job, "File changed during import. Select it again.");
            return;
        }
        std::unique_lock lock(mutex);
        if (cancelled(job))
            return;
        collect();
        publish(std::move(publication));
        saved = {file.getFullPathName(),
                 portablePath(file),
                 fingerprint,
                 frames,
                 reader->sampleRate,
                 channels};
        name = file.getFileName();
        peaks = overview;
        ++revision;
        status = "ready";
        progress = 1;
        valid = true;
        lock.unlock();
        // Hosts must be able to mark the document dirty even with the editor closed.
        if (edited)
            notifyHost.triggerAsyncUpdate();
    }
};

GranularSamples::GranularSamples(std::function<void()> stateChanged)
    : notifyHost(std::move(stateChanged)) {
    for (auto& slot : slots)
        slot = std::make_unique<Slot>(notifyHost);
}
GranularSamples::~GranularSamples() {
    // All state is still valid for listeners until the last worker and queued
    // main-thread callback have finished, including destruction by non-GUI hosts.
    for (auto& slot : slots)
        slot->finishWork();
    notifyHost.cancelPendingUpdate();
}

void GranularSamples::select(int index, const juce::File& file) {
    auto& slot = *slots.at(static_cast<size_t>(index));
    SampleReference ref;
    ref.path = file.getFullPathName();
    slot.schedule(ref, false);
}
void GranularSamples::restore(int index, const SampleReference& ref) {
    slots.at(static_cast<size_t>(index))->schedule(ref, true);
}
void GranularSamples::clear(int index) {
    restore(index, {});
    notifyHost.triggerAsyncUpdate();
}
void GranularSamples::cancel(int index) {
    auto& slot = *slots.at(static_cast<size_t>(index));
    std::lock_guard lock(slot.mutex);
    if (slot.status != "loading")
        return;
    ++slot.generation;
    slot.queued = false;
    slot.status = slot.valid ? "ready" : slot.saved.path.isEmpty() ? "empty" : "missing";
    slot.name = slot.saved.path.replaceCharacter('\\', '/').fromLastOccurrenceOf("/", false, false);
    slot.progress = slot.valid ? 1.0f : 0.0f;
    slot.error.clear();
}
SampleReference GranularSamples::reference(int index) const {
    const auto& slot = *slots.at(static_cast<size_t>(index));
    std::lock_guard lock(slot.mutex);
    return slot.saved;
}
GranularSamples::Metadata GranularSamples::metadata(int index) const {
    const auto& slot = *slots.at(static_cast<size_t>(index));
#ifdef ELECTROBOW_PROFILE_EDITOR
    const auto waiting = juce::Time::getMillisecondCounterHiRes();
#endif
    std::lock_guard lock(slot.mutex);
#ifdef ELECTROBOW_PROFILE_EDITOR
    editorProfileWait(waiting, editorMetadataWaitMs);
#endif
    return {slot.name,     slot.status,       slot.error,      slot.progress,
            slot.revision, slot.saved.frames, slot.saved.rate, slot.saved.channels};
}

bool GranularSamples::Metadata::operator==(const Metadata& other) const {
    const auto fields = [](const Metadata& m) {
        return std::tie(m.name, m.status, m.error, m.progress, m.revision, m.frames, m.sampleRate,
                        m.channels);
    };
    return fields(*this) == fields(other);
}

juce::var GranularSamples::Metadata::toVar() const {
    auto* out = new juce::DynamicObject();
    out->setProperty("name", name);
    out->setProperty("status", status);
    out->setProperty("progress", progress);
    out->setProperty("error", error);
    out->setProperty("revision", revision);
    out->setProperty("frames", static_cast<double>(frames));
    out->setProperty("sampleRate", sampleRate);
    out->setProperty("channels", channels);
    return juce::var(out);
}
juce::var GranularSamples::waveform(int index, int revision) const {
    const auto& slot = *slots.at(static_cast<size_t>(index));
#ifdef ELECTROBOW_PROFILE_EDITOR
    const auto waiting = juce::Time::getMillisecondCounterHiRes();
#endif
    std::lock_guard lock(slot.mutex);
#ifdef ELECTROBOW_PROFILE_EDITOR
    editorProfileWait(waiting, editorWaveformWaitMs);
#endif
    juce::Array<juce::var> result;
    if (slot.valid && revision == slot.revision)
        for (int i = 0; i < std::min<juce::int64>(columns, slot.saved.frames); ++i)
            result.add(slot.peaks[static_cast<size_t>(i)]);
    return result;
}
void GranularSamples::applyPending(EbGranular* engine) noexcept {
    for (size_t i = 0; i < slots.size(); ++i)
        slots[i]->apply(engine, static_cast<int>(i));
}
