import { useEffect, useState, type ReactNode } from "react";
import { getWaveform, sampleCommand, type SampleCommand } from "../juce";
import type { Sample, SlotIndex } from "../types";

type Props = {
  slot: SlotIndex;
  sample: Sample;
  connected: boolean;
  position: number;
  children: ReactNode;
};
export function SampleSlot({ slot, sample, connected, position, children }: Props) {
  const title = slot === 0 ? "Sample A" : "Sample B";
  const [wave, setWave] = useState<{ revision: number; peaks: number[] } | null>(null);
  const [commandError, setCommandError] = useState("");
  const { revision, frames, name, status, progress } = sample;
  // Metadata events can arrive much more frequently than the revision changes.
  // Discard pending responses from a previous file or a closed editor.
  useEffect(() => {
    let current = true;
    if (connected && frames > 0) {
      void getWaveform(slot, revision)
        .then((peaks) => {
          if (current) setWave({ revision, peaks });
        })
        .catch(() => {
          if (current) setCommandError("Waveform unavailable");
        });
    }
    return () => {
      current = false;
    };
  }, [connected, frames, revision, slot]);
  const peaks = frames > 0 && wave?.revision === revision ? wave.peaks : [];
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
        ? "File missing"
        : status === "error"
          ? sample.error || "Load failed"
          : frames > 0
            ? ""
            : connected
              ? "Load WAV or MP3"
              : "Load in plug-in");
  // One bounded, closed peak envelope. A silent source has a flat baseline.
  const path = peaks.length
    ? "M " +
      peaks.map((v, i) => `${i} ${1 - v}`).join(" L ") +
      " L " +
      peaks
        .map((_, i) => `${peaks.length - 1 - i} ${1 + peaks[peaks.length - 1 - i]}`)
        .join(" L ") +
      " Z"
    : "";
  return (
    <section className="sample-slot" aria-label={title} data-slot={slot}>
      <div className="slot-heading">
        <h2>{title}</h2>
        <button
          type="button"
          className="file-display"
          disabled={!connected || status === "loading"}
          aria-label={`${action} ${title}`}
          title={
            connected
              ? `${action} ${title} · WAV / MP3`
              : "Sample import is available in the plug-in"
          }
          onClick={() => invoke("selectSample")}
        >
          <span className="file-name">{name || "Choose sample"}</span>
          <span className="caret" aria-hidden="true">
            ▾
          </span>
        </button>
        {status === "loading" ? (
          <button
            className="file-action"
            onClick={() => invoke("cancelSample")}
            aria-label={`Cancel loading ${title}`}
          >
            Cancel
          </button>
        ) : (
          status !== "empty" && (
            <button
              className="file-action"
              onClick={() => invoke("clearSample")}
              aria-label={`Clear ${title}`}
              title={`Clear ${title}`}
            >
              ×
            </button>
          )
        )}
      </div>
      <div className="wave-display" title={sample.error || name} aria-label={`${title} display`}>
        {path && (
          <svg
            role="img"
            aria-label={`${title} waveform`}
            viewBox={`0 0 ${Math.max(1, peaks.length - 1)} 2`}
            preserveAspectRatio="none"
          >
            <path d={path} fill="currentColor" />
            <line
              x1="0"
              x2={Math.max(1, peaks.length - 1)}
              y1="1"
              y2="1"
              stroke="currentColor"
              vectorEffect="non-scaling-stroke"
              strokeWidth="0.5"
            />
          </svg>
        )}
        {peaks.length > 0 && (
          <span className="play-position" style={{ left: `${position}%` }} aria-hidden="true" />
        )}
        {message && (
          <span className="sample-status" role="status">
            {message}
          </span>
        )}
      </div>
      <div className="sample-dials">{children}</div>
    </section>
  );
}
