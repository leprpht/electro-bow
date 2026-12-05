#include "PluginProcessor.h"
#include "EditorProfile.h"
#include "PluginEditor.h"

#include <algorithm>
#include <cmath>
#include <limits>

namespace {
constexpr int freezeIndex = 8;
constexpr int stateVersion = 2;
constexpr int stateMagic = 0x32474245; // EBG2 little endian, distinct from EBOW
constexpr size_t maxStringBytes = 131072;
constexpr int maxStateBytes = 1024 * 1024;

void writeString(juce::MemoryOutputStream& out, const juce::String& s) {
    const auto length = s.getNumBytesAsUTF8();
    out.writeInt(static_cast<int>(length));
    out.write(s.toRawUTF8(), length);
}
bool readString(juce::MemoryInputStream& in, juce::String& s) {
    if (in.getNumBytesRemaining() < 4)
        return false;
    const auto length = in.readInt();
    if (length < 0 || static_cast<size_t>(length) > maxStringBytes ||
        length > in.getNumBytesRemaining())
        return false;
    if (length == 0) {
        s.clear();
        return true;
    }
    const auto* start = static_cast<const char*>(in.getData()) + in.getPosition();
    if (std::memchr(start, 0, static_cast<size_t>(length)) != nullptr ||
        !juce::CharPointer_UTF8::isValidString(start, length))
        return false;
    s = juce::String::fromUTF8(start, length);
    return in.setPosition(in.getPosition() + length);
}

bool readReference(juce::MemoryInputStream& in, SampleReference& ref) {
    if (!readString(in, ref.path) || !readString(in, ref.homeRelative) ||
        !readString(in, ref.fingerprint) || in.getNumBytesRemaining() < 20)
        return false;
    ref.frames = in.readInt64();
    ref.rate = in.readDouble();
    ref.channels = in.readInt();
    if (ref.path.isEmpty())
        return ref.homeRelative.isEmpty() && ref.fingerprint.isEmpty() && ref.frames == 0 &&
               juce::exactlyEqual(ref.rate, 0.0) && ref.channels == 0;
    const auto relative = ref.homeRelative.replaceCharacter('\\', '/');
    if (relative.startsWithChar('/') ||
        (relative.length() >= 2 && relative[1] == ':' &&
         (relative.length() == 2 || relative[2] == '/')) ||
        juce::StringArray::fromTokens(relative, "/", "").contains(".."))
        return false;
    return ref.frames > 0 && std::isfinite(ref.rate) && ref.rate > 0 &&
           (ref.channels == 1 || ref.channels == 2) && ref.fingerprint.length() == 16 &&
           ref.fingerprint.containsOnly("0123456789abcdef");
}
} // namespace

void ElectroBowAudioProcessor::Context::write(const std::array<float, 3>& next) {
    sequence.fetch_add(1);
    for (size_t i = 0; i < next.size(); ++i)
        values[i].store(next[i]);
    sequence.fetch_add(1);
}
bool ElectroBowAudioProcessor::Context::read(std::array<float, 3>& out, uint32_t& epoch) const {
    epoch = sequence.load();
    if (epoch == 0 || (epoch & 1u) != 0)
        return false;
    for (size_t i = 0; i < out.size(); ++i)
        out[i] = values[i].load();
    return sequence.load() == epoch;
}

ElectroBowAudioProcessor::ElectroBowAudioProcessor()
    : AudioProcessor(BusesProperties()
                         .withInput("Input", juce::AudioChannelSet::stereo(), true)
                         .withOutput("Output", juce::AudioChannelSet::stereo(), true)),
      engine(eb_granular_create(48000), eb_granular_destroy),
      samples([this] { updateHostDisplay(ChangeDetails{}.withNonParameterStateChanged(true)); }) {
    for (size_t i = 0; i < controls.size(); ++i) {
        const auto& d = *eb_granular_parameter(static_cast<int>(i));
        const juce::ParameterID id{d.id, 1};
        if (i == freezeIndex)
            controls[i] = new juce::AudioParameterBool(id, d.name, d.initial >= 0.5f);
        else
            controls[i] = new juce::AudioParameterFloat(
                id, d.name, juce::NormalisableRange<float>(d.minimum, d.maximum, 0.0f, d.skew),
                d.initial, juce::AudioParameterFloatAttributes().withLabel(d.unit));
        addParameter(controls[i]); // AudioProcessor assumes ownership.
    }
}
float ElectroBowAudioProcessor::value(size_t i) const {
    if (i == freezeIndex)
        return static_cast<juce::AudioParameterBool*>(controls[i])->get() ? 1.0f : 0.0f;
    const float v = static_cast<juce::AudioParameterFloat*>(controls[i])->get();
    const auto& d = *eb_granular_parameter(static_cast<int>(i));
    return std::isfinite(v) ? std::clamp(v, d.minimum, d.maximum) : d.initial;
}
void ElectroBowAudioProcessor::prepareToPlay(double rate, int blockSize) {
    prepared = engine && eb_granular_prepare(engine.get(), rate) != 0;
    if (!prepared)
        return;
    dryScratch.setSize(2, blockSize > 0 ? std::min(blockSize, 8192) : 256);
    bypassMix.reset(rate, 0.005);
    firstBlock = true;
    inputLevel.store(0);
    for (auto& center : readCenters)
        center.store(-1.0f, std::memory_order_relaxed);
    setLatencySamples(0);
}
void ElectroBowAudioProcessor::releaseResources() {
    prepared = false;
    reset();
    dryScratch.setSize(0, 0);
}
void ElectroBowAudioProcessor::reset() {
    eb_granular_reset(engine.get());
    firstBlock = true;
    inputLevel.store(0);
    for (auto& center : readCenters)
        center.store(-1.0f, std::memory_order_relaxed);
}
bool ElectroBowAudioProcessor::isBusesLayoutSupported(const BusesLayout& layouts) const {
    const auto input = layouts.getMainInputChannelSet();
    return (input == juce::AudioChannelSet::mono() || input == juce::AudioChannelSet::stereo()) &&
           layouts.getMainOutputChannelSet() == input;
}
void ElectroBowAudioProcessor::processBlock(juce::AudioBuffer<float>& b, juce::MidiBuffer&) {
    render(b, false);
}
void ElectroBowAudioProcessor::processBlockBypassed(juce::AudioBuffer<float>& b,
                                                    juce::MidiBuffer&) {
    render(b, true);
}
void ElectroBowAudioProcessor::render(juce::AudioBuffer<float>& buffer, bool bypassed) {
    juce::ScopedNoDenormals noDenormals;
    const int channels = std::min(buffer.getNumChannels(), getTotalNumInputChannels());
    const int frames = buffer.getNumSamples();
    for (int c = channels; c < buffer.getNumChannels(); ++c)
        buffer.clear(c, 0, frames);
    if (!prepared || channels < 1 || channels > 2 || frames == 0)
        return;
    samples.applyPending(engine.get());
    std::array<float, EB_GRANULAR_PARAM_COUNT> values;
    for (size_t i = 0; i < values.size(); ++i)
        values[i] = value(i);
    std::array<float, 3> ctx{};
    uint32_t epoch = 0;
    const bool restoring =
        requested.sequence.load() != consumed.load() && requested.read(ctx, epoch);
    if (restoring) {
        // Negative strength denotes a preset with no stored Freeze context.
        if (ctx[0] >= 0)
            eb_granular_set_freeze(engine.get(), ctx.data());
        else
            eb_granular_clear_freeze(engine.get());
    }
    const float target = bypassed ? 1.0f : 0.0f;
    if (firstBlock) {
        bypassMix.setCurrentAndTargetValue(target);
        firstBlock = false;
    }
    bypassMix.setTargetValue(target);
    float peak = 0;
    for (int offset = 0; offset < frames;) {
        const int count = std::min(frames - offset, dryScratch.getNumSamples());
        const bool mixDry = bypassed || bypassMix.isSmoothing();
        std::array<float*, 2> output{};
        for (int c = 0; c < channels; ++c) {
            output[static_cast<size_t>(c)] = buffer.getWritePointer(c, offset);
            const auto v = buffer.getMagnitude(c, offset, count);
            if (std::isfinite(v))
                peak = std::max(peak, v);
            if (mixDry)
                dryScratch.copyFrom(c, 0, buffer, c, offset, count);
        }
        eb_granular_process(engine.get(), output.data(), channels, count, values.data());
        if (mixDry)
            for (int i = 0; i < count; ++i) {
                const auto gain = bypassMix.getNextValue();
                for (int c = 0; c < channels; ++c) {
                    const auto dry = dryScratch.getSample(c, i);
                    auto& wet = output[static_cast<size_t>(c)][i];
                    wet += gain * ((std::isfinite(dry) ? dry : 0.0f) - wet);
                    if (gain == 1.0f)
                        wet = std::isfinite(dry) ? dry : 0.0f;
                }
            }
        offset += count;
    }
    for (size_t i = 0; i < readCenters.size(); ++i)
        readCenters[i].store(eb_granular_read_center(engine.get(), static_cast<int>(i)),
                             std::memory_order_relaxed);
    if (!eb_granular_get_freeze(engine.get(), ctx.data()))
        ctx = {-1, 0, 0};
    if (ctx != previousCapture) {
        captured.write(ctx);
        previousCapture = ctx;
    }
    if (restoring)
        consumed.store(epoch);
    inputLevel.store(std::min(1.0f, peak), std::memory_order_relaxed);
}

double ElectroBowAudioProcessor::getTailLengthSeconds() const {
    // VST3 maps infinity to kInfiniteTail. Some hosts only query on activation.
    if (value(freezeIndex) > 0.5f)
        return std::numeric_limits<double>::infinity();
    return 30.0;
}
juce::AudioProcessorEditor* ElectroBowAudioProcessor::createEditor() {
    editorProfileMark("create-editor");
    return new ElectroBowAudioProcessorEditor(*this);
}
juce::AudioProcessor* JUCE_CALLTYPE createPluginFilter() {
    return new ElectroBowAudioProcessor();
}

void ElectroBowAudioProcessor::getStateInformation(juce::MemoryBlock& dest) {
    std::lock_guard lock(stateMutex);
    juce::MemoryOutputStream out(dest, false);
    out.writeInt(stateMagic);
    out.writeInt(stateVersion);
    for (size_t i = 0; i < controls.size(); ++i)
        out.writeFloat(value(i));
    std::array<float, 3> context{-1, 0, 0}, candidate{};
    uint32_t epoch;
    // A project may be re-saved before the first restored processing block.
    if (requested.read(candidate, epoch) && consumed.load() != epoch)
        context = candidate;
    else if (captured.read(candidate, epoch))
        context = candidate;
    for (float v : context)
        out.writeFloat(v);
    for (int i = 0; i < 2; ++i) {
        const auto ref = samples.reference(i);
        writeString(out, ref.path);
        writeString(out, ref.homeRelative);
        writeString(out, ref.fingerprint);
        out.writeInt64(ref.frames);
        out.writeDouble(ref.rate);
        out.writeInt(ref.channels);
    }
}
void ElectroBowAudioProcessor::setStateInformation(const void* data, int bytes) {
    if (!data || bytes < 8 + 4 * (EB_GRANULAR_PARAM_COUNT + 3) || bytes > maxStateBytes)
        return;
    juce::MemoryInputStream in(data, static_cast<size_t>(bytes), false);
    if (in.readInt() != stateMagic)
        return;
    const auto version = in.readInt();
    if (version < 1 || version > stateVersion)
        return;
    std::array<float, EB_GRANULAR_PARAM_COUNT> values;
    for (size_t i = 0; i < values.size(); ++i) {
        values[i] = in.readFloat();
        const auto& d = *eb_granular_parameter(static_cast<int>(i));
        if (!std::isfinite(values[i]) || values[i] < d.minimum || values[i] > d.maximum ||
            (version == 1 && (i == 16 || i == 24) && values[i] > 100.0f) ||
            (i == freezeIndex && values[i] > 0.0f && values[i] < 1.0f))
            return;
    }
    std::array<float, 3> context;
    for (size_t i = 0; i < context.size(); ++i) {
        context[i] = in.readFloat();
        if (i == 0 && juce::exactlyEqual(context[i], -1.0f))
            continue;
        if (!std::isfinite(context[i]) || context[i] < 0 || context[i] > 1)
            return;
    }
    std::array<SampleReference, 2> refs;
    for (auto& ref : refs)
        if (!readReference(in, ref))
            return;
    if (!in.isExhausted())
        return;
    std::lock_guard lock(stateMutex);
    for (int i = 0; i < 2; ++i)
        samples.restore(i, refs[static_cast<size_t>(i)]);
    for (size_t i = 0; i < values.size(); ++i)
        controls[i]->setValueNotifyingHost(controls[i]->convertTo0to1(values[i]));
    requested.write(context);
}

ElectroBowAudioProcessor::UiSnapshot ElectroBowAudioProcessor::getUiSnapshot() const {
    UiSnapshot snapshot;
    for (size_t i = 0; i < controls.size(); ++i)
        snapshot.parameters[i] = value(i);
    for (size_t i = 0; i < readCenters.size(); ++i) {
        snapshot.centers[i] = readCenters[i].load(std::memory_order_relaxed);
        snapshot.slots[i] = samples.metadata(static_cast<int>(i));
    }
    snapshot.level = inputLevel.load(std::memory_order_relaxed);
    return snapshot;
}

bool ElectroBowAudioProcessor::UiSnapshot::operator==(const UiSnapshot& other) const {
    return parameters == other.parameters && centers == other.centers &&
           juce::exactlyEqual(level, other.level) && slots == other.slots;
}

juce::var ElectroBowAudioProcessor::getUiState(bool descriptors) const {
    return getUiSnapshot().toVar(descriptors);
}

juce::var ElectroBowAudioProcessor::UiSnapshot::toVar(bool descriptors) const {
    auto* out = new juce::DynamicObject();
    auto* params = new juce::DynamicObject();
    juce::Array<juce::var> descriptions;
    for (size_t i = 0; i < parameters.size(); ++i) {
        const auto& d = *eb_granular_parameter(static_cast<int>(i));
        params->setProperty(d.id, parameters[i]);
        if (descriptors) {
            auto* p = new juce::DynamicObject();
            p->setProperty("id", juce::String(d.id));
            p->setProperty("name", juce::String(d.name));
            p->setProperty("unit", juce::String(d.unit));
            p->setProperty("minimum", d.minimum);
            p->setProperty("maximum", d.maximum);
            p->setProperty("initial", d.initial);
            p->setProperty("skew", d.skew);
            descriptions.add(juce::var(p));
        }
    }
    out->setProperty("parameters", juce::var(params));
    if (descriptors)
        out->setProperty("descriptors", descriptions);
    out->setProperty("readCenters", juce::Array<juce::var>{centers[0], centers[1]});
    out->setProperty("inputLevel", level);
    out->setProperty("samples", juce::Array<juce::var>{slots[0].toVar(), slots[1].toVar()});
    return juce::var(out);
}
void ElectroBowAudioProcessor::setUiParameter(const juce::String& id, float v) {
    if (!std::isfinite(v))
        return;
    for (size_t i = 0; i < controls.size(); ++i)
        if (controls[i]->paramID == id) {
            if (!uiGestures[i])
                controls[i]->beginChangeGesture();
            controls[i]->setValueNotifyingHost(controls[i]->convertTo0to1(v));
            if (!uiGestures[i])
                controls[i]->endChangeGesture();
            return;
        }
}
void ElectroBowAudioProcessor::setUiGesture(const juce::String& id, bool active) {
    for (size_t i = 0; i < controls.size(); ++i)
        if (controls[i]->paramID == id && uiGestures[i] != active) {
            uiGestures[i] = active;
            if (active)
                controls[i]->beginChangeGesture();
            else
                controls[i]->endChangeGesture();
        }
}
void ElectroBowAudioProcessor::endUiGestures() {
    for (size_t i = 0; i < controls.size(); ++i)
        if (uiGestures[i])
            setUiGesture(controls[i]->paramID, false);
}
