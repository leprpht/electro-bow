import { count, profiling } from "../profile";
import { memo, useId, useRef, useState } from "react";
import type { PointerEvent } from "react";
import { parameterInfo, type ParameterId } from "../types";
import * as styles from "../styles/knob.css";

export type ControlProps = {
  value: number;
  onChange: (id: ParameterId, value: number) => void;
  onGesture: (id: ParameterId, active: boolean) => void;
};
type KnobProps = ControlProps & {
  id: ParameterId;
  label: string;
  accessibleLabel?: string;
  description: string;
};
const marks = Array.from({ length: 11 }, (_, i) => (i - 5) * 25.4);
/** The index paints the existing 254-degree sweep from the parameter fraction.
 * Keep visual layers pointer-transparent so the input owns drag, reset and automation. */
export const Knob = memo(function Knob({
  id,
  label,
  accessibleLabel = label,
  value,
  description,
  onChange,
  onGesture,
}: KnobProps) {
  if (profiling) count("knob-render");
  const hint = useId();
  const drag = useRef<{ pointerId: number; y: number; fraction: number } | null>(null);
  const [dragging, setDragging] = useState(false);
  const spec = parameterInfo[id];
  const span = spec.maximum - spec.minimum;
  const step = spec.unit === "ms" ? 1 : 0.1;
  const fraction = ((value - spec.minimum) / span) ** spec.skew;
  const formatted = id.endsWith("Level")
    ? value === 0
      ? "−∞ dB"
      : `${(20 * Math.log10(value / 100)).toFixed(1)} dB`
    : id === "aRelease" || id === "bRelease"
      ? `${(2 ** (value * 0.04 - 2)).toFixed(2)}×`
      : spec.unit === "Hz"
        ? `${Number(value.toFixed(1))} grains/s`
        : spec.unit === "%"
          ? `${Number(value.toFixed(1))}%`
          : `${Math.round(value)} ms`;
  function atomicChange(next: number) {
    onGesture(id, true);
    onChange(id, next);
    onGesture(id, false);
  }
  function startDrag(event: PointerEvent<HTMLInputElement>) {
    if (event.button !== 0 || drag.current) return;
    event.preventDefault();
    event.currentTarget.focus();
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = { pointerId: event.pointerId, y: event.clientY, fraction };
    setDragging(true);
    onGesture(id, true);
  }
  function moveDrag(event: PointerEvent<HTMLInputElement>) {
    const current = drag.current;
    if (!current || current.pointerId !== event.pointerId) return;
    current.fraction = Math.min(
      1,
      Math.max(0, current.fraction + (current.y - event.clientY) / (event.shiftKey ? 1800 : 180)),
    );
    current.y = event.clientY;
    const steps = Math.round((current.fraction ** (1 / spec.skew) * span) / step);
    onChange(id, Math.min(spec.maximum, Number((spec.minimum + steps * step).toFixed(4))));
  }
  function endDrag(event: PointerEvent<HTMLInputElement>) {
    if (drag.current?.pointerId !== event.pointerId) return;
    drag.current = null;
    setDragging(false);
    onGesture(id, false);
    if (event.currentTarget.hasPointerCapture(event.pointerId))
      event.currentTarget.releasePointerCapture(event.pointerId);
  }
  return (
    <div
      className={`relative flex w-full min-w-0 flex-col items-center justify-center self-center ${styles.control}`}
      data-dragging={dragging || undefined}
    >
      <label htmlFor={id} className={`text-center ${styles.label}`}>
        {label}
      </label>
      <div className={`relative ${styles.dial}`}>
        {marks.map((angle) => (
          <i
            key={angle}
            className={`pointer-events-none absolute inset-0 ${styles.tick}`}
            aria-hidden="true"
            style={{ transform: `rotate(${angle}deg)` }}
          />
        ))}
        <div
          className={`pointer-events-none absolute z-[1] ${styles.rotor}`}
          aria-hidden="true"
          style={{ transform: `rotate(${(fraction - 0.5) * 254}deg)` }}
        />
        <input
          id={id}
          type="range"
          tabIndex={0}
          className={styles.input}
          data-parameter={id}
          aria-label={accessibleLabel}
          aria-describedby={hint}
          aria-valuetext={formatted}
          min={spec.minimum}
          max={spec.maximum}
          step={step}
          value={value}
          onChange={(event) => atomicChange(Number(event.target.value))}
          onPointerDown={startDrag}
          onPointerMove={moveDrag}
          onPointerUp={endDrag}
          onPointerCancel={endDrag}
          onLostPointerCapture={endDrag}
          onDoubleClick={() => atomicChange(spec.initial)}
        />
      </div>
      <output className={styles.value} htmlFor={id} aria-hidden="true">
        {formatted}
      </output>
      <span id={hint} className="sr-only">
        {description} Drag vertically. Hold Shift for fine adjustment. Double-click to reset.
      </span>
    </div>
  );
});
