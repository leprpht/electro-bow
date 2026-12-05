import { useLayoutEffect } from "react";
/** Vite eliminates these probes in the normal production bundle. Marks use
 * this navigation's performance time origin. Counters avoid per-render logging. */
export const profiling = import.meta.env.VITE_ELECTROBOW_PROFILE === "1";
export function mark(stage: string) {
  if (profiling && !performance.getEntriesByName(stage, "mark").length) performance.mark(stage);
}
function diagnosticCounts() {
  const target = window as Window & { editorCounts?: Record<string, number> };
  return (target.editorCounts ??= {});
}
export function count(stage: string) {
  if (profiling) {
    const counts = diagnosticCounts();
    counts[stage] = (counts[stage] || 0) + 1;
  }
}

export const useStartupMarks = profiling
  ? function useMarks(connected: boolean) {
      count("app-render");
      useLayoutEffect(() => {
        mark("first-commit");
        if (connected) {
          mark("synchronized-commit");
          // Two animation callbacks bound a paint opportunity for synchronized controls.
          requestAnimationFrame(() => requestAnimationFrame(() => mark("synchronized-frame")));
        }
      }, [connected]);
    }
  : () => {};

/** Sample actual JUCE promises in diagnostic builds. Byte counts cover the
 * result field only. Keep the timing independent of JSON measurement overhead. */
export async function profileEdit(reply: Promise<unknown>, sent: number) {
  count("edits");
  const totals = diagnosticCounts();
  totals.pending = (totals.pending || 0) + 1;
  totals.peakPending = Math.max(totals.peakPending || 0, totals.pending);
  try {
    const value = await reply;
    totals.roundTripMs = (totals.roundTripMs || 0) + performance.now() - sent;
    mark("first-edit-ack");
    totals.replyBytes =
      (totals.replyBytes || 0) + new TextEncoder().encode(JSON.stringify(value ?? null)).length;
    return value;
  } finally {
    totals.pending--;
  }
}
