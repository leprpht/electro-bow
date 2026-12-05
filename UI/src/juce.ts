import { profileEdit, profiling } from "./profile";
import { getNativeFunction } from "@juce-framework/webview";
import { readState, type PluginState, type ParameterId, type SlotIndex } from "./types";

export function hasNativeBridge(): boolean {
  const functions = window.__JUCE__?.initialisationData?.__juce__functions;
  return !!functions?.includes("getPluginState") && !!functions.includes("setParameter");
}
export async function getPluginState() {
  const functions = window.__JUCE__?.initialisationData?.__juce__functions;
  // The bundled schema supplies descriptors. Older hosts still return them.
  return readState(
    await getNativeFunction(
      functions?.includes("getEditorState") ? "getEditorState" : "getPluginState",
    )(),
  );
}
export function updateParameter(id: ParameterId, value: number) {
  // Older plugins expose only the snapshot-returning command. Both paths
  // acknowledge each physical-unit edit with its own JUCE promise.
  const functions = window.__JUCE__?.initialisationData?.__juce__functions;
  const write = getNativeFunction(
    functions?.includes("setParameterValue") ? "setParameterValue" : "setParameter",
  );
  if (profiling) {
    const sent = performance.now();
    return profileEdit(write(id, value), sent);
  }
  return write(id, value);
}
export function updateGesture(id: ParameterId, active: boolean) {
  return getNativeFunction("setGesture")(id, active);
}
export type SampleCommand = "selectSample" | "cancelSample" | "clearSample";
export function sampleCommand(command: SampleCommand, slot: SlotIndex) {
  return getNativeFunction(command)(slot);
}
export async function getWaveform(slot: SlotIndex, revision: number): Promise<number[]> {
  const result: unknown = await getNativeFunction("getWaveform")(slot, revision);
  if (
    !Array.isArray(result) ||
    result.length > 256 ||
    !result.every((v) => typeof v === "number" && Number.isFinite(v))
  )
    return [];
  return result.map((v) => Math.min(1, Math.max(0, v)));
}
export function subscribeToState(listener: (state: PluginState) => void): () => void {
  const backend = window.__JUCE__?.backend;
  if (!backend) return () => undefined;
  const handle = backend.addEventListener("pluginState", (payload) => {
    const state = readState(payload);
    if (state) listener(state);
  });
  return () => backend.removeEventListener(handle);
}
