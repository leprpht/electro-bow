import schema from "../../rust/dsp/src/granular/parameters.tsv?raw";

export const globalIds = ["gAttack", "gSustain", "gRelease", "gTail"] as const;
export const performanceIds = [
  "gSensitivity",
  "gAttackResponse",
  "gDynamics",
  "gPersistence",
] as const;
export const slotControls = [
  "GrainSize",
  "Density",
  "Position",
  "Drift",
  "Overlap",
  "Texture",
  "Release",
  "Level",
] as const;
export type SlotIndex = 0 | 1;
export type SlotControl = (typeof slotControls)[number];
export type ParameterId =
  | (typeof globalIds)[number]
  | (typeof performanceIds)[number]
  | "gFreeze"
  | `${"a" | "b"}${SlotControl}`;
export type Parameter = {
  id: ParameterId;
  name: string;
  unit: string;
  minimum: number;
  maximum: number;
  initial: number;
  skew: number;
};
export type Sample = {
  status: "empty" | "loading" | "ready" | "missing" | "error";
  progress: number;
  error: string;
  revision: number;
  name: string;
  frames: number;
  sampleRate: number;
  channels: number;
};
export type PluginState = {
  readCenters?: [number, number];
  parameters: Record<ParameterId, number>;
  samples: [Sample, Sample];
};
export function slotId(slot: SlotIndex, control: SlotControl): ParameterId {
  return `${slot === 0 ? "a" : "b"}${control}`;
}

// The JUCE host and browser preview share the Rust parameter table, including its skew.
const descriptors = schema
  .trimEnd()
  .split(/\r?\n/)
  .slice(1)
  .map((line): Parameter => {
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
export const parameterInfo = Object.fromEntries(descriptors.map((p) => [p.id, p])) as Record<
  ParameterId,
  Parameter
>;
const emptySample: Sample = {
  status: "empty",
  name: "",
  error: "",
  revision: 0,
  progress: 0,
  frames: 0,
  sampleRate: 0,
  channels: 0,
};
export const defaultState: PluginState = {
  parameters: Object.fromEntries(descriptors.map((p) => [p.id, p.initial])) as Record<
    ParameterId,
    number
  >,
  samples: [{ ...emptySample }, { ...emptySample }],
};

function record(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}
function isSample(x: unknown): x is Sample {
  return (
    record(x) &&
    ["empty", "loading", "ready", "missing", "error"].includes(String(x.status)) &&
    typeof x.name === "string" &&
    typeof x.error === "string" &&
    ["revision", "progress", "frames", "sampleRate", "channels"].every(
      (key) => typeof x[key] === "number" && Number.isFinite(x[key]),
    )
  );
}
export function readState(raw: unknown): PluginState | null {
  if (
    !record(raw) ||
    !record(raw.parameters) ||
    !Array.isArray(raw.samples) ||
    raw.samples.length !== 2 ||
    !raw.samples.every(isSample)
  )
    return null;
  const parameters = { ...defaultState.parameters };
  for (const { id, minimum, maximum } of descriptors) {
    const value = raw.parameters[id];
    if (typeof value !== "number" || !Number.isFinite(value)) return null;
    parameters[id] = Math.max(minimum, Math.min(maximum, value));
  }
  const centers = raw.readCenters;
  const readCenters: [number, number] | undefined =
    Array.isArray(centers) &&
    centers.length === 2 &&
    centers.every(
      (v) => typeof v === "number" && Number.isFinite(v) && (v === -1 || (v >= 0 && v <= 1)),
    )
      ? [centers[0], centers[1]]
      : undefined;
  return { parameters, readCenters, samples: [raw.samples[0], raw.samples[1]] };
}
