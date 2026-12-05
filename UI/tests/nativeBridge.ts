import { readFileSync } from "node:fs";
import type { Page } from "@playwright/test";
import type { ParameterId, PluginState, SlotIndex } from "../src/types";

export const descriptors = readFileSync(
  new URL("../../rust/dsp/src/granular/parameters.tsv", import.meta.url),
  "utf8",
)
  .trimEnd()
  .split(/\r?\n/)
  .slice(1)
  .map((line) => {
    const [id, name, unit, min, max, initial, skew] = line.split("\t");
    return {
      id: id as ParameterId,
      name,
      unit,
      minimum: Number(min),
      maximum: Number(max),
      initial: Number(initial),
      skew: Number(skew),
    };
  });
const baseSample = {
  status: "empty",
  name: "",
  progress: 0,
  error: "",
  revision: 0,
  frames: 0,
  sampleRate: 0,
  channels: 0,
} as const;
export type Invocation = { name: string; params: unknown[] };
type TestBridge = {
  releaseInitial?: () => void;
  state: PluginState;
  calls: Invocation[];
  peaks: number[][];
  emit: (state: PluginState) => void;
  raw: (raw: unknown) => void;
};
declare global {
  interface Window {
    __testBridge: TestBridge;
  }
}
export async function installNativeBridge(page: Page, deferInitial = false) {
  await page.addInitScript(
    ({ parameters, sample, deferInitial }) => {
      const nativeWindow = window as unknown as {
        __JUCE__: {
          initialisationData: Record<string, string[]>;
          postMessage: (message: string) => void;
          backend: { emitByBackend: (name: string, payload: string) => void };
        };
      };
      const bridge: TestBridge = {
        state: { parameters, samples: [{ ...sample }, { ...sample }] },
        calls: [],
        peaks: [[], []],
        raw(raw) {
          nativeWindow.__JUCE__.backend.emitByBackend("pluginState", JSON.stringify(raw));
        },
        emit(state) {
          this.state = state;
          this.raw(state);
        },
      };
      window.__testBridge = bridge;
      nativeWindow.__JUCE__ = {
        initialisationData: {
          __juce__functions: [
            "getPluginState",
            "setParameter",
            "setGesture",
            "selectSample",
            "clearSample",
            "cancelSample",
            "getWaveform",
          ],
          __juce__platform: [],
          __juce__registeredGlobalEventIds: [],
          __juce__sliders: [],
          __juce__toggles: [],
          __juce__comboBoxes: [],
        },
        postMessage(message) {
          const { eventId, payload } = JSON.parse(message);
          if (eventId !== "__juce__invoke") return;
          bridge.calls.push({ name: payload.name, params: payload.params });
          let result: unknown = bridge.state;
          if (payload.name === "setParameter" || payload.name === "setParameterValue") {
            const [id, value] = payload.params as [ParameterId, number];
            bridge.state.parameters[id] = value;
            if (payload.name === "setParameterValue") result = null;
          }
          if (payload.name === "getWaveform") {
            const [slot, revision] = payload.params as [SlotIndex, number];
            result = bridge.state.samples[slot].revision === revision ? bridge.peaks[slot] : [];
          }
          const complete = () =>
            queueMicrotask(() =>
              nativeWindow.__JUCE__.backend.emitByBackend(
                "__juce__complete",
                JSON.stringify({ promiseId: payload.resultId, result }),
              ),
            );
          if (deferInitial && payload.name === "getPluginState") bridge.releaseInitial = complete;
          else complete();
        },
      };
    },
    {
      parameters: Object.fromEntries(
        descriptors.map((p) => [p.id, p.initial]),
      ) as PluginState["parameters"],
      sample: baseSample,
      deferInitial,
    },
  );
}
