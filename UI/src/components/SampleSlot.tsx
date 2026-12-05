import { mark, profiling } from "../profile";
import { useEffect, useState, type ReactNode } from "react";
import { getWaveform, sampleCommand, type SampleCommand } from "../juce";
import type { Sample, SlotIndex } from "../types";

import * as styles from "../styles/sample.css";

type Props = {
  slot: SlotIndex;
  sample: Sample;
  connected: boolean;
  position: number;
  children: ReactNode;
};
function describePeaks(peaks: number[]): string {
  // One bounded, closed peak envelope. A silent source has a flat baseline.
  return peaks.length
    ? "M " +
        peaks.map((v, i) => `${i} ${1 - v}`).join(" L ") +
        " L " +
        peaks
          .map((_, i) => `${peaks.length - 1 - i} ${1 + peaks[peaks.length - 1 - i]}`)
          .join(" L ") +
        " Z"
    : "";
}
/** Both slots use the same faceplate. The display retains the real peak envelope
 * and read position in place of the reference artwork's slider handles. */
export function SampleSlot({ slot, sample, connected, position, children }: Props) {
  const title = slot === 0 ? "Sample A" : "Sample B";
  const [wave, setWave] = useState<{ revision: number; path: string; width: number } | null>(null);
  const [commandError, setCommandError] = useState("");
  const { revision, frames, name, status, progress } = sample;
  // Metadata events can arrive much more frequently than the revision changes.
  // Discard pending responses from a previous file or a closed editor.
  useEffect(() => {
    let current = true;
    if (connected && frames > 0) {
      void getWaveform(slot, revision)
        .then((peaks) => {
          if (current)
            setWave({ revision, path: describePeaks(peaks), width: Math.max(1, peaks.length - 1) });
        })
        .catch(() => {
          if (current) setCommandError("Waveform unavailable");
        });
    }
    return () => {
      current = false;
    };
  }, [connected, frames, revision, slot]);
  const visibleWave = frames > 0 && wave?.revision === revision && wave.path ? wave : null;
  function invoke(command: SampleCommand) {
    setCommandError("");
    void sampleCommand(command, slot).catch(() => setCommandError("Sample command failed"));
  }
  const action = status === "missing" ? "Locate" : frames > 0 ? "Replace" : "Load";
  const message =
    commandError ||
    (status === "loading"
      ? `Loading ${Math.round(Math.max(0, Math.min(1, progress)) * 100)}%`
      : status === "missing"
        ? sample.error || "File missing"
        : status === "error"
          ? sample.error || "Load failed"
          : frames > 0
            ? ""
            : connected
              ? "Load WAV or MP3"
              : "Load in plug-in");
  return (
    <section
      className={`flex min-w-0 flex-col px-[1.4cqw] pt-[.65cqw] pb-[.85cqw] compact:px-2.5 compact:py-2 ${styles.panel}`}
      data-status={status}
      aria-label={title}
      data-slot={slot}
    >
      <div className="mb-[.65cqw] flex h-[3cqw] min-w-0 items-center gap-[.65cqw] compact:mb-1.5 compact:h-7 compact:gap-2">
        <h2
          className={`flex w-[34%] shrink-0 items-center gap-[1.2cqw] pl-[.35cqw] whitespace-nowrap compact:w-auto compact:gap-2 ${styles.heading}`}
        >
          {title}
        </h2>
        <button
          type="button"
          className={`flex min-w-0 flex-1 cursor-pointer items-center justify-between gap-2 px-[1.1cqw] py-[.27cqw] disabled:cursor-default compact:px-2 ${styles.fileButton}`}
          disabled={!connected || status === "loading"}
          aria-label={`${action} ${title}`}
          title={
            connected
              ? `${action} ${title} · WAV / MP3`
              : "Sample import is available in the plug-in"
          }
          onClick={() => invoke("selectSample")}
        >
          <span className="file-name truncate">{name || "Choose sample"}</span>
          <span className={`mb-[.2em] shrink-0 ${styles.caret}`} aria-hidden="true" />
        </button>
        {status === "loading" ? (
          <button
            className={`shrink-0 cursor-pointer px-[.55em] py-[.27cqw] ${styles.fileButton}`}
            onClick={() => invoke("cancelSample")}
            aria-label={`Cancel loading ${title}`}
          >
            Cancel
          </button>
        ) : (
          status !== "empty" && (
            <button
              className={`shrink-0 cursor-pointer px-[.55em] py-[.27cqw] ${styles.fileButton}`}
              onClick={() => invoke("clearSample")}
              aria-label={`Clear ${title}`}
              title={`Clear ${title}`}
            >
              ×
            </button>
          )
        )}
      </div>
      <div
        className={`relative grid h-[3.05cqw] shrink-0 place-items-center overflow-hidden compact:h-8 ${styles.well}`}
        title={sample.error || name}
        aria-label={`${title} display`}
      >
        {visibleWave && (
          <svg
            ref={
              profiling
                ? (node) => {
                    if (node) mark("waveform-" + slot);
                  }
                : undefined
            }
            className="absolute inset-x-0 top-[8%] h-[82%] w-full"
            role="img"
            aria-label={`${title} waveform`}
            viewBox={`0 0 ${visibleWave.width} 2`}
            preserveAspectRatio="none"
          >
            <path d={visibleWave.path} fill="currentColor" />
            <line
              x1="0"
              x2={visibleWave.width}
              y1="1"
              y2="1"
              stroke="currentColor"
              vectorEffect="non-scaling-stroke"
              strokeWidth="0.5"
            />
          </svg>
        )}
        {visibleWave && (
          <span
            className={`play-position pointer-events-none absolute inset-y-0 ${styles.position}`}
            style={{ left: `${position}%` }}
            aria-hidden="true"
          />
        )}
        {message && (
          <span
            className={`relative z-[1] max-w-full truncate text-center ${styles.status}`}
            role="status"
          >
            {message}
          </span>
        )}
      </div>
      <div
        className={`grid flex-1 grid-cols-4 grid-rows-2 items-center pt-[.45cqw] compact:gap-y-3 compact:pt-2 ${styles.bank}`}
      >
        {children}
      </div>
    </section>
  );
}
