#include "PluginEditor.h"
#include "EditorProfile.h"

#include <ElectroBowWebUIData.h>

#include <cstring>

namespace {
// A page with only an event subscriber still gets the legacy heartbeat. Waiting
// until its document exists avoids queueing state into an initializing WebView.
class EditorBrowser final : public juce::WebBrowserComponent {
  public:
    EditorBrowser(const Options& options, std::function<void()> loaded)
        : WebBrowserComponent(options), onLoad(std::move(loaded)) {}

  private:
    void pageFinishedLoading(const juce::String& url) override {
        if (url.startsWith(getResourceProviderRoot())) {
            editorProfileMark("document-loaded");
            onLoad();
        }
    }
    std::function<void()> onLoad;
};

std::optional<juce::WebBrowserComponent::Resource> makeResource(const char* resourceName,
                                                                const char* mimeType) {
    int size = 0;
    const char* data = ElectroBowWebUIData::getNamedResource(resourceName, size);

    if (data == nullptr || size <= 0)
        return std::nullopt;

    std::vector<std::byte> bytes(static_cast<std::size_t>(size));
    std::memcpy(bytes.data(), data, static_cast<std::size_t>(size));

    editorProfileMark("resource-copy-complete");
    return juce::WebBrowserComponent::Resource{std::move(bytes), mimeType};
}
int sampleSlot(const juce::Array<juce::var>& args) {
    if (args.isEmpty() || !(args[0].isInt() || args[0].isInt64() || args[0].isDouble()))
        return -1;
    const auto value = static_cast<double>(args[0]);
    if (juce::exactlyEqual(value, 0.0))
        return 0;
    return juce::exactlyEqual(value, 1.0) ? 1 : -1;
}
bool number(const juce::var& value) {
    return value.isInt() || value.isInt64() || value.isDouble();
}
} // namespace

ElectroBowAudioProcessorEditor::ElectroBowAudioProcessorEditor(ElectroBowAudioProcessor& p)
    : AudioProcessorEditor(&p), processorRef(p) {
    editorProfileMark("constructor-entry");
    setResizable(true, true);
    setResizeLimits(800, 500, 1982, 1240);
    getConstrainer()->setFixedAspectRatio(1586.0 / 992.0);
    setSize(1100, 688);
    browserError.setJustificationType(juce::Justification::centred);
    browserError.setColour(juce::Label::textColourId, juce::Colours::white);
    addChildComponent(browserError);
    browserError.setBounds(getLocalBounds().reduced(30));

    editorProfileMark("native-setup-done");
    const auto writeParameter = [this](bool returnState) {
        return [this, returnState](const juce::Array<juce::var>& args, auto complete) {
#ifdef ELECTROBOW_PROFILE_EDITOR
            const auto sent = juce::Time::getMillisecondCounterHiRes();
#endif
            if (args.size() == 2 && args[0].isString() && number(args[1])) {
                processorRef.setUiParameter(args[0].toString(), static_cast<float>(args[1]));
                lastState.reset(); // Echo host rounding even if the native value stayed equal.
            }
            complete(returnState ? processorRef.getUiState() : juce::var{});
#ifdef ELECTROBOW_PROFILE_EDITOR
            static thread_local double maxima[] = {-1, -1};
            editorProfileDuration(returnState ? "snapshot-edit" : "ack-edit", sent,
                                  maxima[returnState ? 1 : 0]);
#endif
        };
    };
    const auto readState = [this](bool compact) {
        return [this, compact](const juce::Array<juce::var>&, auto complete) {
            editorProfileMark("state-request");
            if (!isTimerRunning())
                startTimerHz(15);
            changesOnly = compact;
            lastState.reset(); // The first timer tick also reconciles a dropped initial reply.
            complete(processorRef.getUiState(!compact));
            editorProfileMark("state-response");
        };
    };
    auto options =
        juce::WebBrowserComponent::Options{}
            .withNativeIntegrationEnabled()
            .withNativeFunction("getPluginState", readState(false))
            .withNativeFunction("getEditorState", readState(true))
            .withNativeFunction("setGesture",
                                [this](const juce::Array<juce::var>& args, auto complete) {
                                    if (args.size() == 2 && args[0].isString() && args[1].isBool())
                                        processorRef.setUiGesture(args[0].toString(),
                                                                  static_cast<bool>(args[1]));
                                    // A host update masked by an active drag must be delivered
                                    // again at its end.
                                    lastState.reset();
                                    complete({});
                                })
            .withNativeFunction("setParameter", writeParameter(true))
            .withNativeFunction("setParameterValue", writeParameter(false))
            .withNativeFunction("selectSample",
                                [this](const juce::Array<juce::var>& args, auto complete) {
                                    const auto slot = sampleSlot(args);
                                    if (args.size() == 1 && slot >= 0)
                                        chooseSample(slot);
                                    complete({});
                                })
            .withNativeFunction("cancelSample",
                                [this](const juce::Array<juce::var>& args, auto complete) {
                                    const auto slot = sampleSlot(args);
                                    if (args.size() == 1 && slot >= 0)
                                        processorRef.sampleSlots().cancel(slot);
                                    complete({});
                                })
            .withNativeFunction("clearSample",
                                [this](const juce::Array<juce::var>& args, auto complete) {
                                    const auto slot = sampleSlot(args);
                                    if (args.size() == 1 && slot >= 0)
                                        processorRef.sampleSlots().clear(slot);
                                    complete({});
                                })
            .withNativeFunction("getWaveform",
                                [this](const juce::Array<juce::var>& args, auto complete) {
                                    const auto slot = sampleSlot(args);
                                    if (args.size() == 2 && slot >= 0 && number(args[1])) {
                                        const double revision = static_cast<double>(args[1]);
                                        if (revision >= 0 &&
                                            revision <= std::numeric_limits<int>::max() &&
                                            std::floor(revision) == revision) {
                                            complete(processorRef.sampleSlots().waveform(
                                                slot, static_cast<int>(revision)));
                                            return;
                                        }
                                    }
                                    complete(juce::Array<juce::var>{});
                                })
            .withResourceProvider([this](const juce::String& url) { return getResource(url); });

#if JUCE_WINDOWS
    // The default folder is next to the DAW executable, often in Program Files.
    // Keep our browser profile in a writable, plugin-specific local directory.
    editorProfileMark("profile-directory-start");
    auto browserData = juce::File::getSpecialLocation(juce::File::windowsLocalAppData)
                           .getChildFile("ElectroBow Granular")
                           .getChildFile("WebView2");
#ifdef ELECTROBOW_PROFILE_EDITOR
    // An isolated path measures fresh WebView2 profiles without touching the DAW's profile.
    const auto diagnosticPath =
        juce::SystemStats::getEnvironmentVariable("ELECTROBOW_WEBVIEW2_PROFILE", {});
    if (juce::File::isAbsolutePath(diagnosticPath))
        browserData = juce::File(diagnosticPath);
#endif
    if (browserData.createDirectory().failed()) {
        browserError.setText("ElectroBow could not create its browser data folder:\n" +
                                 browserData.getFullPathName() +
                                 "\nCheck that your user account can write to this folder.",
                             juce::dontSendNotification);
        browserError.setVisible(true);
        return;
    }

    editorProfileMark("profile-directory-done");
    options =
        options.withBackend(juce::WebBrowserComponent::Options::Backend::webview2)
            .withWinWebView2Options(
                juce::WebBrowserComponent::Options::WinWebView2{}.withUserDataFolder(browserData));

    // JUCE otherwise silently falls back to IE, which cannot serve our embedded
    // resources or run the React UI. Give the user an actionable native message.
    editorProfileMark("capability-start");
    if (!juce::WebBrowserComponent::areOptionsSupported(options)) {
        browserError.setText("ElectroBow could not start Microsoft Edge WebView2.\n"
                             "Install or repair the Microsoft Edge WebView2 Evergreen Runtime, "
                             "then restart your DAW.",
                             juce::dontSendNotification);
        browserError.setVisible(true);
        return;
    }
    editorProfileMark("capability-done");
#endif

    editorProfileMark("browser-construction-start");
    webComponent = std::make_unique<EditorBrowser>(options, [this] { startTimerHz(15); });
    editorProfileMark("browser-constructed");
    addAndMakeVisible(*webComponent);
    webComponent->setBounds(getLocalBounds());
    editorProfileMark("navigate");
    webComponent->goToURL(juce::WebBrowserComponent::getResourceProviderRoot());
}

ElectroBowAudioProcessorEditor::~ElectroBowAudioProcessorEditor() {
#ifdef ELECTROBOW_PROFILE_EDITOR
    std::clog << "thread-max-slot-wait-ms metadata " << editorMetadataWaitMs << " waveform "
              << editorWaveformWaitMs << '\n';
#endif
    stopTimer();
    for (auto& chooser : choosers)
        chooser.reset();
    webComponent.reset();
    processorRef.endUiGestures();
}

std::optional<juce::WebBrowserComponent::Resource>
ElectroBowAudioProcessorEditor::getResource(const juce::String& url) const {
    // Resource-provider URLs differ slightly between JUCE backends. Normalize
    // the final path component so query strings/fragments and leading slashes
    // cannot make an embedded asset look missing.
    auto path = url.fromLastOccurrenceOf("/", false, false);

    if (path.isEmpty())
        path = "index.html";

    path = path.upToFirstOccurrenceOf("?", false, false).upToFirstOccurrenceOf("#", false, false);

    editorProfileMark(path.toRawUTF8());
    if (path == "index.html")
        return makeResource("index_html", "text/html");

    if (path == "app.js")
        return makeResource("app_js", "text/javascript");

    if (path == "app.css")
        return makeResource("app_css", "text/css");

    return std::nullopt;
}

void ElectroBowAudioProcessorEditor::chooseSample(int slot) {
    auto& chooser = choosers[static_cast<size_t>(slot)];
    if (chooser != nullptr)
        return;
    // Give the shell a concrete initial folder even on systems without a Desktop folder.
    // Replacing or locating a sample starts beside the previous recording when possible.
    auto directory = juce::File::getSpecialLocation(juce::File::userHomeDirectory);
    const auto path = processorRef.sampleSlots().reference(slot).path;
    if (juce::File::isAbsolutePath(path)) {
        const auto previous = juce::File(path).getParentDirectory();
        if (previous.isDirectory())
            directory = previous;
    }
    if (!directory.isDirectory())
        directory = juce::File::getSpecialLocation(juce::File::tempDirectory);
    chooser = std::make_unique<juce::FileChooser>(slot == 0 ? "Load Sample A" : "Load Sample B",
                                                  directory, "*.wav;*.mp3", true, false, this);
    chooser->launchAsync(juce::FileBrowserComponent::openMode |
                             juce::FileBrowserComponent::canSelectFiles,
                         [weak = juce::Component::SafePointer<ElectroBowAudioProcessorEditor>(this),
                          slot](const juce::FileChooser& result) {
                             if (weak == nullptr)
                                 return;
                             const auto file = result.getResult();
                             if (file != juce::File{})
                                 weak->processorRef.sampleSlots().select(slot, file);
                             weak->choosers[static_cast<size_t>(slot)].reset();
                         });
}

void ElectroBowAudioProcessorEditor::timerCallback() {
    if (webComponent == nullptr || !webComponent->isShowing())
        return;

    auto current = processorRef.getUiSnapshot();
    if (changesOnly && lastState && *lastState == current)
        return;

    webComponent->emitEventIfBrowserIsVisible("pluginState", current.toVar());
    lastState = std::move(current);
}

void ElectroBowAudioProcessorEditor::paint(juce::Graphics& g) {
    g.fillAll(juce::Colour(0xff171612));
}

void ElectroBowAudioProcessorEditor::resized() {
    browserError.setBounds(getLocalBounds().reduced(30));
    if (webComponent != nullptr)
        webComponent->setBounds(getLocalBounds());
}
