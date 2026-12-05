# ElectroBow Granular VST3 and regression targets
cmake_minimum_required(VERSION 3.22)

project(ElectroBow VERSION 2.0.3)

set(CMAKE_EXPORT_COMPILE_COMMANDS ON)

include(CTest)
include(cmake/RustDsp.cmake)

# ---------------------------------------------------------------------------
# JUCE

set(_default_juce "$ENV{JUCE_PATH}")
if(NOT _default_juce)
    set(_default_juce "${CMAKE_CURRENT_SOURCE_DIR}/JUCE")
endif()
set(JUCE_PATH "${_default_juce}" CACHE PATH "Path to the JUCE source tree")

if(NOT JUCE_PATH)
    message(FATAL_ERROR
        "ElectroBow: JUCE was not found. Set JUCE_PATH to the JUCE source tree.")
endif()

if(NOT EXISTS "${JUCE_PATH}/CMakeLists.txt")
    message(FATAL_ERROR
        "ElectroBow: JUCE CMakeLists.txt was not found at '${JUCE_PATH}'.")
endif()

add_subdirectory("${JUCE_PATH}" JUCE)

# ---------------------------------------------------------------------------
# React/TypeScript/Tailwind Web UI.
#
# The frontend is built into three deterministic files and embedded in the
# plugin binary below. This keeps installed VST3 bundles self-contained.

set(ELECTROBOW_UI_DIR "${CMAKE_CURRENT_SOURCE_DIR}/UI")
set(ELECTROBOW_UI_DIST_DIR "${ELECTROBOW_UI_DIR}/dist")
find_program(NPM_EXECUTABLE npm)
if(NOT NPM_EXECUTABLE)
    message(FATAL_ERROR
        "ElectroBow: npm was not found. Install Node.js 20+ and npm, then run "
        "'npm ci' in UI/.")
endif()

option(ELECTROBOW_PROFILE_EDITOR "Build a diagnostic editor with native and browser startup timing" OFF)
if(ELECTROBOW_PROFILE_EDITOR)
    # Isolate instrumented assets from both UI/dist and the release BinaryData inputs.
    set(ELECTROBOW_UI_DIST_DIR "${CMAKE_CURRENT_BINARY_DIR}/profile-ui")
    set_source_files_properties(Source/PluginProcessor.cpp Source/PluginEditor.cpp Source/GranularSamples.cpp
        PROPERTIES COMPILE_DEFINITIONS ELECTROBOW_PROFILE_EDITOR=1)
    set(_ui_build "${CMAKE_COMMAND}" -E env VITE_ELECTROBOW_PROFILE=1
        "${NPM_EXECUTABLE}" run build -- --outDir "${ELECTROBOW_UI_DIST_DIR}")
endif()
set(ELECTROBOW_UI_FILES
    "${ELECTROBOW_UI_DIST_DIR}/index.html"
    "${ELECTROBOW_UI_DIST_DIR}/app.js"
    "${ELECTROBOW_UI_DIST_DIR}/app.css")

if(NOT EXISTS "${ELECTROBOW_UI_DIR}/node_modules")
    message(FATAL_ERROR
        "ElectroBow: UI dependencies are not installed. Run 'npm ci' in UI/ "
        "before configuring CMake.")
endif()

foreach(UI_FILE IN LISTS ELECTROBOW_UI_FILES)
    if(NOT ELECTROBOW_PROFILE_EDITOR AND NOT EXISTS "${UI_FILE}")
        message(FATAL_ERROR
            "ElectroBow: built UI assets are missing. Run 'npm run build' in UI/ "
            "before configuring CMake.")
    endif()
endforeach()

file(GLOB_RECURSE ELECTROBOW_UI_SOURCES CONFIGURE_DEPENDS
    "${ELECTROBOW_UI_DIR}/src/*")
# Keep root files out of the recursive glob: matching index.html/package.json
# recursively also picks up dist and node_modules, including our own outputs.
list(APPEND ELECTROBOW_UI_SOURCES
    "${CMAKE_CURRENT_SOURCE_DIR}/rust/dsp/src/granular/parameters.tsv"
    "${ELECTROBOW_UI_DIR}/index.html"
    "${ELECTROBOW_UI_DIR}/package.json"
    "${ELECTROBOW_UI_DIR}/package-lock.json"
    "${ELECTROBOW_UI_DIR}/tsconfig.json"
    "${ELECTROBOW_UI_DIR}/vite.config.ts")

if(NOT ELECTROBOW_PROFILE_EDITOR)
    set(_ui_build "${NPM_EXECUTABLE}" run build)
endif()
add_custom_command(
    OUTPUT ${ELECTROBOW_UI_FILES}
    COMMAND ${_ui_build}
    WORKING_DIRECTORY "${ELECTROBOW_UI_DIR}"
    DEPENDS ${ELECTROBOW_UI_SOURCES}
    COMMENT "Building ElectroBow React/Tailwind UI"
    VERBATIM)

add_custom_target(ElectroBowWebUI DEPENDS ${ELECTROBOW_UI_FILES})

juce_add_binary_data(ElectroBowWebUIData
    NAMESPACE ElectroBowWebUIData
    HEADER_NAME ElectroBowWebUIData.h
    SOURCES ${ELECTROBOW_UI_FILES})

# The binary-data target has custom commands for generated C++ sources. Make
# those commands wait for the frontend build on multi-config generators such
# as Visual Studio, otherwise parallel builds can compile the files too soon.
add_dependencies(ElectroBowWebUIData ElectroBowWebUI)

# Legacy component dependencies are needed only by their regression tests.
if(BUILD_TESTING)
# ---------------------------------------------------------------------------
# aubio 0.4.9 - vendored in ThirdParty/aubio-src.
#
# Minimal static target for pitch detection using aubio's YIN algorithm.
# FFTW is not used. pitchyinfft.c is intentionally excluded.

set(AUBIO_SRC_DIR
    "${CMAKE_CURRENT_SOURCE_DIR}/ThirdParty/aubio-src"
    CACHE PATH
    "Path to the vendored aubio 0.4.9 source tree")

if(NOT EXISTS "${AUBIO_SRC_DIR}/src/aubio.h")
    message(FATAL_ERROR
        "ElectroBow: aubio sources not found at "
        "'${AUBIO_SRC_DIR}/src/aubio.h'. "
        "Expected layout: ThirdParty/aubio-src/src/aubio.h")
endif()

# Minimal replacement for aubio's waf-generated config.h.

file(WRITE
    "${CMAKE_CURRENT_BINARY_DIR}/aubio_config/config.h"
[=[
#ifndef AUBIO_CONFIG_H
#define AUBIO_CONFIG_H

#define _USE_MATH_DEFINES 1

#include <math.h>
#include <stdint.h>

#define HAVE_STDINT_H 1
#define HAVE_STDLIB_H 1
#define HAVE_STRING_H 1
#define HAVE_MATH_H 1
#define HAVE_MATH_FUNC 1
#define HAVE_LOCALE_H 1
#define HAVE_STRINGS_H 1
#define HAVE_TIME_H 1
#define HAVE_STDARG_H 1
#define HAVE_C99_VARARGS_MACROS 1

#define HAVE_UNISTD_H 0
#define HAVE_GETOPT_H 0
#define HAVE_WINSOCK2_H 0

#define HAVE_SNDFILE_H 0
#define HAVE_SAMPLERATE_H 0

#define HAVE_AUBIO_DOUBLE 0

#define HAVE_INTERNAL_FFTW_H 0
#define HAVE_OOURA 0
#define HAVE_KISS_FFT 0

#define HAVE_GSL 0
#define HAVE_JACK 0
#define HAVE_PULSEAUDIO 0
#define HAVE_PORTAUDIO 0
#define HAVE_RTMIDI 0
#define HAVE_MIDI 0

#define HAVE_SOURCE_APPLE 0
#define HAVE_SOURCE_JACK 0
#define HAVE_SOURCE_PULSEAUDIO 0
#define HAVE_SOURCE_WASAPI 0
#define HAVE_SOURCE_COREAUDIO 0
#define HAVE_SOURCE_WINHS 0
#define HAVE_SOURCE_AUDIO_UNIT 0

#define HAVE_SINK_APPLE 0
#define HAVE_SINK_JACK 0
#define HAVE_SINK_PULSEAUDIO 0
#define HAVE_SINK_WINMM 0
#define HAVE_SINK_SOUNDIO 0

#endif
]=])

# ---------------------------------------------------------------------------
# Minimal aubio source set for YIN pitch detection.

set(AUBIO_SOURCES
    "${AUBIO_SRC_DIR}/src/fvec.c"
    "${AUBIO_SRC_DIR}/src/mathutils.c"
    "${AUBIO_SRC_DIR}/src/musicutils.c"
    "${AUBIO_SRC_DIR}/src/vecutils.c"
    "${AUBIO_SRC_DIR}/src/pitch/pitchyin.c"
    "${CMAKE_CURRENT_SOURCE_DIR}/ThirdParty/aubio_log.c"
)

add_library(aubio_static STATIC ${AUBIO_SOURCES})

set_target_properties(aubio_static
    PROPERTIES
        POSITION_INDEPENDENT_CODE ON)

target_include_directories(aubio_static
    PUBLIC
        "${AUBIO_SRC_DIR}/src"
    PRIVATE
        "${CMAKE_CURRENT_BINARY_DIR}/aubio_config")

target_compile_definitions(aubio_static
    PRIVATE
        HAVE_CONFIG_H=1)

# ---------------------------------------------------------------------------
# STK 5.0.1 - minimal bowed-string model.

set(STK_SRC_DIR
    "${CMAKE_CURRENT_SOURCE_DIR}/ThirdParty/stk"
    CACHE PATH
    "Path to the vendored STK source tree")

if(NOT EXISTS "${STK_SRC_DIR}/include/Bowed.h")
    message(FATAL_ERROR
        "ElectroBow: STK Bowed.h not found at "
        "'${STK_SRC_DIR}/include/Bowed.h'. "
        "Expected layout: ThirdParty/stk/include/Bowed.h")
endif()

set(STK_SOURCES
    "${STK_SRC_DIR}/src/Stk.cpp"
    "${STK_SRC_DIR}/src/DelayL.cpp"
    "${STK_SRC_DIR}/src/OnePole.cpp"
    "${STK_SRC_DIR}/src/BiQuad.cpp"
    "${STK_SRC_DIR}/src/SineWave.cpp"
    "${STK_SRC_DIR}/src/ADSR.cpp"
    "${STK_SRC_DIR}/src/Bowed.cpp"
)

add_library(stk_bowed STATIC ${STK_SOURCES})

set_target_properties(stk_bowed
    PROPERTIES
        POSITION_INDEPENDENT_CODE ON)

target_include_directories(stk_bowed
    PUBLIC
        "${STK_SRC_DIR}/include")

target_compile_features(stk_bowed
    PRIVATE
        cxx_std_17)

target_compile_definitions(stk_bowed
    PRIVATE
        _USE_MATH_DEFINES=1)

endif()

# ---------------------------------------------------------------------------
# VST3 plugin.

juce_add_plugin(ElectroBow
    COMPANY_NAME "Unholy People"
    BUNDLE_ID "com.unholypeople.electrobow.granular"
    IS_SYNTH FALSE
    NEEDS_MIDI_INPUT FALSE
    NEEDS_MIDI_OUTPUT FALSE
    IS_MIDI_EFFECT FALSE
    EDITOR_WANTS_KEYBOARD_FOCUS FALSE
    COPY_PLUGIN_AFTER_BUILD FALSE
    PLUGIN_MANUFACTURER_CODE Elcb
    PLUGIN_CODE Eg02
    FORMATS VST3
    PRODUCT_NAME "ElectroBow Granular"
    NEEDS_WEB_BROWSER TRUE
    NEEDS_WEBVIEW2 TRUE)

# JUCE writes moduleinfo.json after its initial signing pass. Sign the final
# bundle so both native and universal Release outputs can be loaded directly.
if(APPLE)
    find_program(ELECTROBOW_CODESIGN codesign REQUIRED)
    add_custom_command(TARGET ElectroBow_VST3 POST_BUILD
        COMMAND "${ELECTROBOW_CODESIGN}" --force --sign - "$<TARGET_BUNDLE_DIR:ElectroBow_VST3>"
        COMMAND "${ELECTROBOW_CODESIGN}" --verify --deep --strict "$<TARGET_BUNDLE_DIR:ElectroBow_VST3>"
        COMMENT "Signing the completed VST3 bundle" VERBATIM)
endif()

# ---------------------------------------------------------------------------
# ElectroBow source files.

target_sources(ElectroBow
    PRIVATE
        Source/PluginProcessor.cpp
        Source/GranularSamples.cpp
        Source/PluginEditor.cpp
        Source/PluginProcessor.h
        Source/FilterBank.h
        Source/PluginEditor.h)

add_dependencies(ElectroBow ElectroBowWebUIData)

target_compile_features(ElectroBow
    PRIVATE
        cxx_std_17)

# ---------------------------------------------------------------------------
# Plugin compile definitions.

target_compile_definitions(ElectroBow
    PRIVATE
        _USE_MATH_DEFINES=1
        JUCE_USE_MP3AUDIOFORMAT=1
        JUCE_WEB_BROWSER=1
        # NEEDS_WEBVIEW2 links the static loader; select it in JUCE too so the
        # installed plugin never searches the DAW's DLL path for a loader.
        JUCE_USE_WIN_WEBVIEW2_WITH_STATIC_LINKING=1
        JUCE_USE_CURL=0
        JUCE_VST3_CAN_REPLACE_VST2=0)

# ---------------------------------------------------------------------------
# Link JUCE and the Rust DSP.

target_link_libraries(ElectroBow
    PRIVATE
        juce::juce_audio_utils
        juce::juce_gui_extra
        juce::juce_dsp
        ElectroBowWebUIData
        ElectroBowRust

    PUBLIC
        juce::juce_recommended_config_flags
        juce::juce_recommended_lto_flags
        juce::juce_recommended_warning_flags)

# ---------------------------------------------------------------------------
# Unit tests.

if(BUILD_TESTING)
    add_executable(ElectroBowFilterBankTests
        tests/FilterBankTests.cpp
        Source/legacy/PluginProcessor.cpp)
    target_compile_features(ElectroBowFilterBankTests PRIVATE cxx_std_17)
    target_compile_definitions(ElectroBowFilterBankTests PRIVATE
        ELECTROBOW_TEST_BUILD=1
        JUCE_USE_CURL=0
        JucePlugin_Name="ElectroBow")
    target_link_libraries(ElectroBowFilterBankTests PRIVATE
        ElectroBowRust
        juce::juce_core
        juce::juce_graphics
        juce::juce_audio_processors_headless)
    add_test(NAME ElectroBowFilterBankTests COMMAND ElectroBowFilterBankTests)

    add_executable(ElectroBowPitchDetectorTests
        tests/PitchDetectorTests.cpp)

    target_include_directories(ElectroBowPitchDetectorTests
        PRIVATE
            "${AUBIO_SRC_DIR}/src"
            "${STK_SRC_DIR}/include")

    target_compile_features(ElectroBowPitchDetectorTests
        PRIVATE
            cxx_std_17)

    target_compile_definitions(ElectroBowPitchDetectorTests
        PRIVATE
            ELECTROBOW_TEST_BUILD=1
            M_SQRT1_2=0.70710678118654752440
            JUCE_USE_CURL=0
            JucePlugin_Name="ElectroBow")

    target_link_libraries(ElectroBowPitchDetectorTests
        PRIVATE
            juce::juce_core
            juce::juce_graphics
            juce::juce_audio_processors_headless
            aubio_static
            stk_bowed)

    add_test(
        NAME ElectroBowPitchDetectorTests
        COMMAND ElectroBowPitchDetectorTests)

    # Test the same processor, editor, Rust archive and embedded resources as the plugin.
    set(_editor_tests GranularProcessorTests EditorSmokeTests)
    if(ELECTROBOW_PROFILE_EDITOR)
        list(APPEND _editor_tests EditorStartupBench)
    endif()
    foreach(test_name IN LISTS _editor_tests)
        set(target ElectroBow${test_name})
        add_executable(${target} tests/${test_name}.cpp)
        target_compile_features(${target} PRIVATE cxx_std_17)
        target_include_directories(${target} PRIVATE
            $<TARGET_PROPERTY:ElectroBow,INCLUDE_DIRECTORIES>)
        target_compile_definitions(${target} PRIVATE
            $<TARGET_PROPERTY:ElectroBow,COMPILE_DEFINITIONS>)
        target_link_libraries(${target} PRIVATE ElectroBow)
        if(test_name STREQUAL "EditorStartupBench")
            add_test(NAME ${target} COMMAND ${target} empty 800)
        else()
            add_test(NAME ${target} COMMAND ${target})
        endif()
    endforeach()
    set_tests_properties(ElectroBowEditorSmokeTests PROPERTIES TIMEOUT 150)

    # This host dynamically scans and instantiates the finished VST3 bundle.
    add_executable(ElectroBowPackageTests tools/validation-rs/native/granular.cpp)
    target_compile_features(ElectroBowPackageTests PRIVATE cxx_std_17)
    target_compile_definitions(ElectroBowPackageTests PRIVATE
        JUCE_PLUGINHOST_VST3=1 JUCE_USE_CURL=0 JUCE_WEB_BROWSER=0
        ELECTROBOW_PACKAGE_VERSION="${PROJECT_VERSION}")
    target_link_libraries(ElectroBowPackageTests PRIVATE juce::juce_audio_processors_headless juce::juce_audio_formats)
    add_dependencies(ElectroBowPackageTests ElectroBow_VST3)
    get_target_property(_bundle ElectroBow_VST3 JUCE_PLUGIN_ARTEFACT_FILE)
    set(_fixture "${CMAKE_CURRENT_BINARY_DIR}/granular-fixture")
    add_test(NAME ElectroBowPrepareFrozenFixture COMMAND ElectroBowGranularProcessorTests --fixture "${_fixture}")
    set_tests_properties(ElectroBowPrepareFrozenFixture PROPERTIES FIXTURES_SETUP frozen_state
        WORKING_DIRECTORY "${CMAKE_CURRENT_SOURCE_DIR}")
    add_test(NAME ElectroBowPackageTests COMMAND ElectroBowPackageTests "${_bundle}" "${_fixture}/frozen.state"
        "${CMAKE_CURRENT_SOURCE_DIR}/tools/validation/fixtures/acoustic")
    set_tests_properties(ElectroBowPackageTests PROPERTIES FIXTURES_REQUIRED frozen_state)
endif()
