import { style } from "@vanilla-extract/css";
import {
  compact,
  diameter,
  finish,
  keyboardFocus,
  labelGap,
  labelSize,
  legend,
} from "./finish.css";

export const control = style({ gap: labelGap });
export const label = style({
  ...legend,
  fontSize: labelSize,
  "@media": { [compact]: { letterSpacing: ".06em" } },
});

/** Fixed cap and knurled skirt share one light source. Only the copper index
 * rotates, leaving highlights, cast shadow and the range input stationary. */
export const dial = style({
  width: diameter,
  aspectRatio: "1",
  borderRadius: "50%",
  selectors: { ".app-shell:not([data-pointer-focus]) &:focus-within": keyboardFocus },
  "::before": {
    content: '""',
    position: "absolute",
    inset: "13% 11% 8%",
    borderRadius: "50%",
    pointerEvents: "none",
    background:
      "repeating-conic-gradient(from 3deg, transparent 0deg 1.6deg, #63594c25 2.1deg, #fff5 3.2deg, transparent 4deg), linear-gradient(110deg, #c0b7ae, #ded7cf 34%, #b9aea2 72%, #92877b)",
    boxShadow: "inset 0 -1px 2px #706457, 0 .2cqw .22cqw #493b2d55, .19cqw .65cqw .78cqw #62503c55",
  },
  "::after": {
    content: '""',
    position: "absolute",
    inset: "8% 11% 15%",
    borderRadius: "50%",
    pointerEvents: "none",
    background: `${finish.grain}, linear-gradient(145deg, #fcfaf8, #eae5e0 66%, #ddd7d1)`,
    boxShadow:
      "inset .13cqw .31cqw .12cqw #fff, inset -.07cqw -.12cqw .1cqw #d0c8bf, 0 0 0 1px #cfc7bd",
  },
});

export const tick = style({
  "::before": {
    content: '""',
    position: "absolute",
    left: "49.25%",
    top: 0,
    height: "5%",
    width: "1.5%",
    minWidth: 1,
    borderRadius: "1px",
    background: finish.ink,
    boxShadow: finish.engraving,
  },
});

export const rotor = style({
  // Center the rotation axis on the raised face, slightly above the skirt.
  inset: "8% 11% 15%",
  "::before": {
    content: '""',
    position: "absolute",
    left: "48.5%",
    top: "4%",
    width: "3%",
    minWidth: "1.6px",
    height: "28%",
    borderRadius: "1px",
    background: finish.copper,
    boxShadow: "inset 1px 0 0 #dc8c61, 0 0 0 1px #fffbf2",
  },
});

/** The transparent native range remains the only interactive layer on the dial. */
export const input = style({
  position: "absolute",
  zIndex: 2,
  left: "50%",
  top: "50%",
  transform: "translate(-50%, -50%)",
  width: "max(100%, 44px)",
  height: "max(100%, 44px)",
  opacity: 0,
  cursor: "ns-resize",
  touchAction: "none",
  margin: 0,
});

export const value = style({
  position: "absolute",
  zIndex: 3,
  top: "100%",
  left: "50%",
  transform: "translate(-50%, -10%)",
  padding: ".15em .5em",
  borderRadius: 3,
  color: finish.light,
  background: finish.ink,
  fontSize: "max(11px, 1cqw)",
  lineHeight: 1.15,
  whiteSpace: "nowrap",
  pointerEvents: "none",
  opacity: 0,
  selectors: {
    [`${control}:hover &, .app-shell:not([data-pointer-focus]) ${control}:focus-within &, ${control}[data-dragging] &`]:
      { opacity: 1 },
  },
});
