// Optional development host for scenarios that the stricter picker/reopen smoke
// test cannot represent. Each process measures one cold open and one warm open.
#include "../Source/PluginEditor.h"

#include <chrono>
#include <iostream>
#include <thread>

class EditorStartupBench final : public juce::JUCEApplication, private juce::Timer {
  public:
    const juce::String getApplicationName() override {
        return "ElectroBow startup benchmark";
    }
    const juce::String getApplicationVersion() override {
        return "1";
    }

    void initialise(const juce::String&) override {
        const auto args = getCommandLineParameterArray();
        const juce::StringArray modes{"empty",   "one",     "two",     "restore",
                                      "loading", "playing", "instance"};
        if (args.size() < 2 || !modes.contains(args[0])) {
            fail("Expected scenario, editor width and (for restore/loading) fixture path");
            return;
        }
        mode = args[0];
        width = juce::jlimit(800, 1982, args[1].getIntValue());
        if (mode == "restore" || mode == "loading") {
            if (args.size() != 3 || !juce::File::isAbsolutePath(args[2]) ||
                !(fixture = juce::File(args[2])).existsAsFile()) {
                fail("An absolute fixture path is required");
                return;
            }
        }
        prepareInstance();
        if (mode == "playing") {
            processor->prepareToPlay(48000, 480);
            audio = std::thread([this] {
                juce::AudioBuffer<float> block(2, 480);
                juce::MidiBuffer midi;
                auto next = std::chrono::steady_clock::now();
                while (!stop.load()) {
                    for (int i = 0; i < 480; ++i)
                        for (int channel = 0; channel < 2; ++channel)
                            block.setSample(channel, i, 0.1f * std::sin(i * 0.13f));
                    processor->processBlock(block, midi);
                    next += std::chrono::milliseconds(10);
                    std::this_thread::sleep_until(next);
                }
            });
        }
        open();
        startTimer(25);
    }

    void shutdown() override {
        stopTimer();
        stop.store(true);
        if (audio.joinable())
            audio.join();
        editor.reset();
        otherEditor.reset();
    }

  private:
    void fail(const juce::String& reason) {
        std::cerr << reason << std::endl;
        setApplicationReturnValue(1);
        quit();
    }
    void prepareInstance() {
        processor = std::make_unique<ElectroBowAudioProcessor>();
        if (mode == "restore") {
            juce::MemoryBlock state;
            fixture.loadFileAsData(state);
            processor->setStateInformation(state.getData(), static_cast<int>(state.getSize()));
        } else if (mode != "empty") {
            const auto recording = juce::File(__FILE__)
                                       .getSiblingFile("fixtures")
                                       .getChildFile("granular-tones-vbr.mp3");
            processor->sampleSlots().select(0, recording);
            if (mode == "two" || mode == "playing")
                processor->sampleSlots().select(1, recording);
        }
    }
    void open() {
        if (mode == "loading")
            processor->sampleSlots().select(1, fixture);
        processor->setUiParameter("gSensitivity", warm ? 29.0f : 73.0f);
        at = juce::Time::getMillisecondCounterHiRes();
        editor.reset(processor->createEditor());
        editor->setSize(width, juce::roundToInt(width * (992.0 / 1586.0)));
        editor->addToDesktop(juce::ComponentPeer::windowIsTemporary);
        editor->setVisible(true);
        browser = nullptr;
        for (auto* child : editor->getChildren())
            if (auto* web = dynamic_cast<juce::WebBrowserComponent*>(child))
                browser = web;
        if (!browser)
            fail("Browser unavailable");
        edited = false;
    }
    void timerCallback() override {
        const auto now = juce::Time::getMillisecondCounterHiRes();
        if (now - at > 60000) {
            fail("Timed out waiting for synchronized controls and a host edit");
            return;
        }
        if (pending || browser == nullptr)
            return;
        if (edited) {
            if (static_cast<float>(processor->getUiState()["parameters"]["gSensitivity"]) != 64.0f)
                return;
            if (warm) {
                if (otherProcessor &&
                    static_cast<float>(
                        otherProcessor->getUiState()["parameters"]["gSensitivity"]) != 47.0f)
                    fail("Instance parameter crossed editor boundary");
                else
                    quit();
                return;
            }
            if (mode == "instance") {
                otherEditor = std::move(editor);
                otherProcessor = std::move(processor);
                otherProcessor->setUiParameter("gSensitivity", 47.0f);
                prepareInstance();
            } else {
                juce::Component::SafePointer<juce::WebBrowserComponent> weak(browser);
                editor.reset();
                if (weak != nullptr) {
                    fail("Browser outlived its editor");
                    return;
                }
            }
            warm = true;
            open();
            return;
        }
        pending = true;
        const auto script = juce::String("((mode, expected) => {") + R"JS(
            const input = document.querySelector('#gSensitivity');
            const slots = [...document.querySelectorAll('[data-slot]')];
            if (document.querySelector('[data-connection]')?.textContent !== 'Connected' ||
                document.querySelectorAll('input[type=range]:enabled').length !== 24 ||
                Number(input?.value) !== expected || slots.length !== 2) return null;
            const status = slots.map(s => s.dataset.status);
            const waves = slots.map(s => !!s.querySelector('svg path[d]'));
            if (mode === 'empty' && !status.every(s => s === 'empty')) return null;
            if (mode !== 'empty' && !waves[0]) return null;
            if (['two','restore','playing'].includes(mode) && !waves[1]) return null;
            if (mode === 'loading' && !['ready','loading'].includes(status[1])) return null;
            Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(input, '64');
            input.dispatchEvent(new Event('input',{bubbles:true}));
            return {status, waves, width: innerWidth, browserNow: performance.now(),
                sync: performance.getEntriesByName('synchronized-commit')[0]?.startTime};
        })()JS" + mode.quoted() +
                            "," + (warm ? "29)" : "73)");
        browser->evaluateJavascript(script, [this, now](auto result) {
            pending = false;
            const auto* value = result.getResult();
            if (value == nullptr || !value->isObject())
                return;
            const auto received = juce::Time::getMillisecondCounterHiRes();
            const auto midpoint = (received + now) * 0.5 - at;
            std::cout << "scenario " << mode << " width " << width << " warm " << warm
                      << " synchronized-ms "
                      << midpoint - static_cast<double>((*value)["browserNow"]) +
                             static_cast<double>((*value)["sync"])
                      << " uncertainty-ms " << (received - now) * 0.5 << " state "
                      << juce::JSON::toString(*value, true) << std::endl;
            edited = true;
        });
    }

    juce::String mode;
    juce::File fixture;
    int width = 1100;
    bool warm = false, edited = false, pending = false;
    double at = 0;
    std::unique_ptr<ElectroBowAudioProcessor> processor, otherProcessor;
    std::unique_ptr<juce::AudioProcessorEditor> editor, otherEditor;
    juce::WebBrowserComponent* browser = nullptr;
    std::atomic<bool> stop{false};
    std::thread audio;
};

#if JUCE_WINDOWS
int main() {
    juce::JUCEApplicationBase::createInstance = []() -> juce::JUCEApplicationBase* {
        return new EditorStartupBench();
    };
    return juce::JUCEApplicationBase::main();
}
#else
START_JUCE_APPLICATION(EditorStartupBench)
#endif
