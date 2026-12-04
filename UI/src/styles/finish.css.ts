import { createVar } from "@vanilla-extract/css";
import grain from "../assets/metal-grain.svg?raw";

/** Shared enamel, engraving and hardware finishes. The bundled grain is a small
 * static tile, so moving a pointer never re-renders a noise filter on the dial. */
export const finish = {
  ink: "#393533",
  muted: "#5b524b",
  copper: "#b95830",
  focus: "#86411f",
  edge: "#b8ada3",
  light: "#fffcf8",
  grain: `url("data:image/svg+xml,${encodeURIComponent(grain)}")`,
  engraving: "0 1px 0 #fff",
  recess: "inset 0 1px 3px #53483b42, 0 1px 0 #fff",
  chrome:
    "conic-gradient(from 25deg, #f8f6f0, #9b938a 17%, #ece9e2 34%, #72695e 51%, #c2b9ae 65%, #fffdf7 82%, #9a9186 93%, #f8f6f0)",
} as const;

export const compact = "(max-width: 640px)";

/** Each bank supplies its faceplate-relative dimensions to the same rotary control. */
export const diameter = createVar();
export const labelSize = createVar();
export const labelGap = createVar();

export const legend = {
  fontWeight: 600,
  lineHeight: 1.1,
  letterSpacing: "0.16em",
  textTransform: "uppercase",
  textShadow: finish.engraving,
} as const;

export const keyboardFocus = { outline: `2px solid ${finish.focus}`, outlineOffset: 2 };
