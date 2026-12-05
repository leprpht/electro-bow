#include "../Source/PluginEditor.h"

#include <iostream>

// Use the production editor, binary assets and JUCE implementation from the
// plugin target. A browser that falls back to IE must fail this test even if
// the C++ build itself succeeds.
class EditorSmokeTests final : public juce::JUCEApplication,
                               private juce::Timer,
                               private juce::AudioProcessorListener {
  public:
    const juce::String getApplicationName() override {
        return "ElectroBow editor smoke test";
    }
    const juce::String getApplicationVersion() override {
        return "1.0";
    }

    void initialise(const juce::String& args) override {
        compareReplies = args.trim() == "--compare-replies";
        driveFileDialogs = args.trim() == "--file-dialogs";
        std::cout << "Native picker mode: " << (driveFileDialogs ? "on" : "off") << std::endl;
        processor = std::make_unique<ElectroBowAudioProcessor>();
        processor->addListener(this);
        if (!driveFileDialogs)
            processor->sampleSlots().select(0, juce::File(__FILE__)
                                                   .getSiblingFile("fixtures")
                                                   .getChildFile("granular-tones-vbr.mp3"));
        openEditor();
        startTimer(100);
    }

    void shutdown() override {
        stopTimer();
        editor.reset();
        processor->removeListener(this);
        processor.reset();
    }

  private:
    void audioProcessorParameterChanged(juce::AudioProcessor*, int, float) override {}
    void audioProcessorChanged(juce::AudioProcessor*, const ChangeDetails& details) override {
        if (details.nonParameterStateChanged)
            fileChangeNotified = true;
    }
    void openEditor() {
        // Distinct from the frontend defaults, so a rendered but disconnected
        // React page cannot pass. Reopening also checks browser teardown/reuse.
        processor->setUiParameter("gSensitivity", completedLoads == 0 ? 73.0f : 29.0f);
        processor->setUiParameter("gFreeze", completedLoads == 0 ? 0.0f : 1.0f);
        openedAt = juce::Time::getMillisecondCounterHiRes();
        editor.reset(processor->createEditor());
        const auto constructed = juce::Time::getMillisecondCounterHiRes();
        std::cout << "open-start-ms " << juce::String(openedAt, 3) << " constructor-ms "
                  << juce::String(constructed - openedAt, 3) << std::endl;
        editor->addToDesktop(juce::ComponentPeer::windowIsTemporary);
        editor->setVisible(true);
        browser = nullptr;
        for (auto* child : editor->getChildren())
            if (auto* candidate = dynamic_cast<juce::WebBrowserComponent*>(child))
                browser = candidate;

        if (browser == nullptr) {
            for (auto* child : editor->getChildren())
                if (auto* label = dynamic_cast<juce::Label*>(child);
                    label != nullptr && label->isVisible())
                    lastResult = label->getText();
        }
        std::cout << "Editor open " << completedLoads + 1 << ": browser component "
                  << (browser != nullptr ? "created" : "unavailable") << std::endl;

        automationSent = automationVerified = false;
        reportedEdits = false;
        ready = false;
        uiChangeRequested = false;
        evaluationPending = false;
        // A cold WebView2 profile can take longer than 20 seconds to load on
        // hosted Windows runners. Keep checking the actual UI and native bridge
        // throughout this budget; a blank page must still fail the test.
#if JUCE_WINDOWS
        deadline = openedAt + 60000.0;
#else
        deadline = openedAt + (driveFileDialogs ? 60000.0 : 20000.0);
#endif
    }

    void finish(bool passed) {
        stopTimer();
        if (passed)
            std::cout << "Embedded HTML, React, CSS and native state loaded on open and reopen.\n";
        else
            std::cerr << "Editor failed to load embedded UI and native state after "
                      << (juce::Time::getMillisecondCounterHiRes() - openedAt) / 1000.0
                      << " seconds: " << lastResult << '\n';
        setApplicationReturnValue(passed ? 0 : 1);
        quit();
    }

    struct KnobEdit {
        const char* parameter;
        double value;
    };

    static constexpr KnobEdit edits[] = {
        {"gRelease", 160},   {"gTail", 432},   {"gDynamics", 86},       {"gPersistence", 380},
        {"gAttack", 172},    {"gSustain", 78}, {"gAttackResponse", 26}, {"gSensitivity", 64},
        {"aGrainSize", 320}, {"aDensity", 18}, {"aPosition", 64},       {"aDrift", 28},
        {"aOverlap", 62},    {"aTexture", 84}, {"aRelease", 72},        {"aLevel", 220},
        {"bGrainSize", 360}, {"bDensity", 32}, {"bPosition", 76},       {"bDrift", 38},
        {"bOverlap", 82},    {"bTexture", 52}, {"bRelease", 68},        {"bLevel", 240}};
    double editValue(const KnobEdit& edit) const {
        return completedLoads == 0 ? edit.value : edit.value * 0.5;
    }

    bool importedSlotsRender() {
        processor->prepareToPlay(48000, 256);
        processor->setUiParameter("gFreeze", 1.0f);
        juce::MidiBuffer midi;
        juce::AudioBuffer<float> audio(2, 256);
        for (int slot = 0; slot < 2; ++slot) {
            processor->setUiParameter("aLevel", slot == 0 ? 100.0f : 0.0f);
            processor->setUiParameter("bLevel", slot == 1 ? 100.0f : 0.0f);
            processor->reset();
            float peak = 0;
            for (int block = 0; block < 120; ++block) {
                audio.clear();
                processor->processBlock(audio, midi);
                if (block > 40)
                    peak = std::max(peak, audio.getMagnitude(0, 0, 256));
            }
            if (!(peak > 0.001f))
                return false;
        }
        return true;
    }

    void timerCallback() override {
        if (ready) {
            if (!automationVerified) {
                if (juce::Time::getMillisecondCounterHiRes() > deadline) {
                    lastResult = "Host automation did not reach the open editor";
                    finish(false);
                    return;
                }
                if (!automationSent) {
                    for (auto* control : processor->getParameters())
                        if (auto* parameter = dynamic_cast<juce::RangedAudioParameter*>(control);
                            parameter && parameter->paramID == "gSensitivity")
                            parameter->setValueNotifyingHost(parameter->convertTo0to1(81.0f));
                    automationSent = true;
                }
                if (!evaluationPending) {
                    evaluationPending = true;
                    browser->evaluateJavascript(
                        "Number(document.querySelector('#gSensitivity')?.value) === 81",
                        [this](auto result) {
                            evaluationPending = false;
                            if (const auto* value = result.getResult())
                                automationVerified = static_cast<bool>(*value);
                        });
                }
                return;
            }
            if (!uiChangeRequested) {
                uiChangeRequested = true;
                // Exercise the compatibility path on the first diagnostic open
                // and the small acknowledgement on the second, using the same UI.
                if (compareReplies && completedLoads == 0)
                    browser->evaluateJavascript(
                        "window.__JUCE__.initialisationData.__juce__functions = "
                        "window.__JUCE__.initialisationData.__juce__functions.filter(n => n !== "
                        "'setParameterValue')");
                juce::Array<juce::var> values;
                for (const auto& edit : edits)
                    values.add(juce::var(juce::Array<juce::var>{juce::var(edit.parameter),
                                                                juce::var(editValue(edit))}));
                browser->evaluateJavascript(juce::String(R"JS(
                    (edits => {
                        const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
                        for (const [label, value] of edits) {
                            const input = document.querySelector(`input[data-parameter="${label}"]`);
                            setter.call(input, String(value));
                            input.dispatchEvent(new Event('input', { bubbles: true }));
                        }
                        document.querySelector('[role="switch"]').click();
                    })()JS") + juce::JSON::toString(values) +
                                            ")");
                return;
            }

            const auto parameters = processor->getUiState().getProperty("parameters", {});
            const float expectedFreeze = completedLoads == 0 ? 1.0f : 0.0f;
            if (std::abs(static_cast<float>(parameters["gFreeze"]) - expectedFreeze) > 0.01f) {
                if (juce::Time::getMillisecondCounterHiRes() > deadline) {
                    lastResult = "Freeze did not reach host";
                    finish(false);
                }
                return;
            }
            for (const auto& edit : edits) {
                const auto value = static_cast<double>(parameters.getProperty(edit.parameter, -1));
                if (std::abs(value - editValue(edit)) > 0.0001) {
                    if (juce::Time::getMillisecondCounterHiRes() > deadline) {
                        lastResult = juce::String("Editor write did not reach ") + edit.parameter +
                                     " expected " + juce::String(editValue(edit), 6) + " got " +
                                     juce::String(value, 6);
                        finish(false);
                    }
                    return;
                }
            }

            if (compareReplies && !reportedEdits) {
                if (evaluationPending)
                    return;
                evaluationPending = true;
                browser->evaluateJavascript("window.editorCounts", [this](auto result) {
                    evaluationPending = false;
                    if (const auto* data = result.getResult();
                        data && data->isObject() && static_cast<int>((*data)["edits"]) == 25 &&
                        static_cast<int>((*data)["pending"]) == 0) {
                        std::cout << "edit-profile " << juce::JSON::toString(*data, true)
                                  << std::endl;
                        reportedEdits = true;
                    } else if (juce::Time::getMillisecondCounterHiRes() > deadline) {
                        lastResult = "Missing diagnostic edit acknowledgements";
                        finish(false);
                    }
                });
                return;
            }
            std::cout << "edits-confirmed-ms "
                      << juce::Time::getMillisecondCounterHiRes() - openedAt << std::endl;
            if (++completedLoads == 2) {
                const bool audible = !driveFileDialogs || importedSlotsRender();
                if (!audible)
                    lastResult = "A selected sample did not render in isolation";
                finish(audible);
            } else {
                editor.reset();
                openEditor();
            }
            return;
        }

        if (browser == nullptr || juce::Time::getMillisecondCounterHiRes() > deadline) {
            finish(false);
            return;
        }

        if (evaluationPending)
            return;

        evaluationPending = true;
        const auto expectedValue = completedLoads == 0 ? "73" : "29";
        const auto script = juce::String("(() => { const driveFileDialogs = ") +
                            (driveFileDialogs ? "true;" : "false;") + R"JS(
                const shell = document.querySelector('.app-shell');
                const character = document.querySelector('input[data-parameter="gSensitivity"]');
                const waveform = document.querySelector('[data-slot="0"] svg path')?.getAttribute('d');
                const realPeak = Number(waveform?.split(' ')[2]);
                if (driveFileDialogs && document.querySelector('[data-connection]')?.textContent === 'Connected') {
                    const load = document.querySelector('[aria-label="Load Sample A"]:enabled')
                        || (waveform && document.querySelector('[aria-label="Load Sample B"]:enabled'));
                    if (load && !load.dataset.chooserRequested) {
                        load.dataset.chooserRequested = '1';
                        load.click();
                    }
                }
                const ready = (!driveFileDialogs ||
                    (document.querySelector('[data-slot="1"] .file-name')?.textContent === 'Picker B.wav'
                    && document.querySelector('[data-slot="1"] svg path')?.getAttribute('d')?.length > 100))
                    && !!shell && !!character
                    && document.querySelectorAll('input[type="range"]').length === 24
                    && document.querySelectorAll('input[type="range"]:enabled').length === 24
                    && document.querySelector('[data-parameter="gFreeze"][role="switch"]')
                    && document.querySelectorAll('[data-slot]').length >= 2
                    && !!waveform && realPeak >= 0 && realPeak <= 1
                    && waveform.includes(' L 200 0.')
                    && document.querySelector('[data-slot="0"] .file-name')?.textContent === 'granular-tones-vbr.mp3'
                    && document.fonts.status === 'loaded'
                    && document.documentElement.scrollWidth <= window.innerWidth
                    && document.documentElement.scrollHeight <= window.innerHeight
                    && document.querySelector('[data-connection]')?.textContent === "Connected"
                    && Math.abs(shell.clientWidth / shell.clientHeight - 1586 / 992) < 0.01
                    && Math.abs(Number(character.value) - )JS" +
                            expectedValue + R"JS() < 0.001;
                return {
                    ready,
                    driveFileDialogs,
                    fileControls: Array.from(document.querySelectorAll('.file-name'), item => ({
                        text: item.textContent, label: item.parentElement?.getAttribute('aria-label'),
                        requested: item.parentElement?.dataset.chooserRequested
                    })),
                    url: location.href,
                    documentState: document.readyState,
                    html: document.documentElement.outerHTML.slice(0, 1200),
                    timing: {
                        marks: Object.fromEntries(performance.getEntriesByType('mark').map(e => [e.name, e.startTime])),
                        paints: Object.fromEntries(performance.getEntriesByType('paint').map(e => [e.name, e.startTime])),
                        navigation: performance.getEntriesByType('navigation')[0]?.domContentLoadedEventEnd,
                        counts: window.editorCounts
                    },
                    resources: performance.getEntriesByType('resource').map(entry => ({
                        name: entry.name,
                        duration: entry.duration,
                        size: entry.transferSize
                    })),
                    text: document.body ? document.body.innerText.slice(0, 200) : '',
                    sliders: document.querySelectorAll('input[type="range"]').length,
                    connected: document.querySelector('[data-connection]')?.textContent === "Connected",
                    viewport: [innerWidth, innerHeight],
                    layout: [document.documentElement, document.body, document.querySelector('#root'), shell]
                        .map(el => el && [el.clientWidth, el.clientHeight, getComputedStyle(el).width]),
                    width: shell?.clientWidth,
                    character: character ? character.value : ''
                };
            })()
        )JS";
        browser->evaluateJavascript(script, [this](auto result) {
            evaluationPending = false;
            if (const auto* value = result.getResult()) {
                ready = fileChangeNotified && static_cast<bool>(value->getProperty("ready", false));
                lastResult = juce::JSON::toString(*value);
                if (ready) {
                    // A tiny second round trip brackets performance.now() in the native clock.
                    // Midpoint alignment is uncertain by at most half the measured round trip.
                    const auto sent = juce::Time::getMillisecondCounterHiRes() - openedAt;
                    std::cout << "ready-observed-ms " << sent << " browser-timing "
                              << juce::JSON::toString((*value)["timing"], true) << " resources "
                              << juce::JSON::toString((*value)["resources"], true) << std::endl;
                    browser->evaluateJavascript("performance.now()", [this, sent](auto sample) {
                        if (auto* now = sample.getResult()) {
                            const auto received =
                                juce::Time::getMillisecondCounterHiRes() - openedAt;
                            std::cout << "navigation-origin-ms "
                                      << (sent + received) * 0.5 - static_cast<double>(*now)
                                      << " uncertainty-ms " << (received - sent) * 0.5 << std::endl;
                        }
                    });
                }
            } else if (const auto* error = result.getError()) {
                lastResult = error->message;
            }
        });
    }

    std::unique_ptr<ElectroBowAudioProcessor> processor;
    std::unique_ptr<juce::AudioProcessorEditor> editor;
    juce::WebBrowserComponent* browser = nullptr;
    double deadline = 0.0;
    double openedAt = 0.0;
    int completedLoads = 0;
    bool driveFileDialogs = false, compareReplies = false, reportedEdits = false;
    bool automationSent = false, automationVerified = false;
    bool fileChangeNotified = false;
    bool ready = false;
    bool uiChangeRequested = false;
    bool evaluationPending = false;
    juce::String lastResult = "browser unavailable or JavaScript did not respond";
};

#if JUCE_WINDOWS
// Keep console output for CTest, but use the no-argument GUI entry point that
// JUCE compiled into the production plugin (not the _CONSOLE-only overload).
int main() {
    juce::JUCEApplicationBase::createInstance = []() -> juce::JUCEApplicationBase* {
        return new EditorSmokeTests();
    };
    return juce::JUCEApplicationBase::main();
}
#else
START_JUCE_APPLICATION(EditorSmokeTests)
#endif
