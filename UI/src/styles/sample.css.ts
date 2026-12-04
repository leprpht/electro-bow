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

export const panel = style({
  borderRadius: "1.8cqw",
  border: `1px solid ${finish.edge}`,
  background: `${finish.grain}, linear-gradient(125deg, #ece7e2, #f8f5f2 43%, #eae5e0)`,
  boxShadow:
    "inset 0 0 0 2px #fffcf8, inset 0 .22cqw .52cqw #bbada16b, 0 .18cqw .12cqw #95897c85, 0 .4cqw .6cqw #7f70602e",
  "@media": { [compact]: { borderRadius: 14 } },
});

/** The reference's amber lens follows the slot's published readiness.
 * Text in the well continues to carry the full loading and error messages. */
export const heading = style({
  ...legend,
  fontSize: "max(14px, 1.6cqw)",
  letterSpacing: ".12em",
  "::before": {
    content: '""',
    width: ".66em",
    height: ".66em",
    borderRadius: "50%",
    background: "radial-gradient(circle at 36% 30%, #ffdec1, #cc8965 45%, #a46c51 75%)",
    boxShadow: "0 0 0 1px #aa8f7a, 0 0 0 3px #fff9",
  },
  selectors: {
    [`${panel}[data-status=ready] &::before`]: {
      background: "radial-gradient(circle at 40% 30%, #fff6d8, #ffa46a 42%, #c56b3f 75%)",
      boxShadow: "0 0 0 1px #ae785d, 0 0 0 3px #fff9, 0 0 .7em #ffae6977",
    },
  },
});

export const fileButton = style({
  border: `1px solid ${finish.edge}`,
  borderRadius: ".55em",
  background: "linear-gradient(175deg, #e1dcd6, #f6f3ef 75%)",
  boxShadow: finish.recess,
  fontSize: "max(12px, 1.16cqw)",
  color: finish.ink,
  lineHeight: 1.35,
  ":focus-visible": keyboardFocus,
  selectors: { "&:enabled:hover": { borderColor: "#968675" } },
});
export const caret = style({
  width: ".57em",
  height: ".57em",
  border: "solid currentColor",
  borderWidth: "0 1.5px 1.5px 0",
  transform: "translateY(-20%) rotate(45deg)",
});

/** The lower graduation is printed on the well. Only revisioned native peaks
 * and their existing position overlay draw into the central viewing area. */
export const well = style({
  border: `1px solid ${finish.edge}`,
  borderRadius: ".68cqw",
  background: "linear-gradient(180deg, #d8d1c9, #e9e4dd 36%, #f2ede7 100%)",
  boxShadow: finish.recess,
  color: "#99502e",
  "::after": {
    content: '""',
    position: "absolute",
    bottom: 1,
    left: "2%",
    right: "2%",
    height: "13%",
    background: "repeating-linear-gradient(90deg,#95867488 0 1px,transparent 1px 6.25%)",
    pointerEvents: "none",
  },
});
export const position = style({
  width: 2,
  background: finish.ink,
  boxShadow: "0 0 0 1px #fff9",
  transform: "translateX(-50%)",
});
export const status = style({
  padding: "0 .55em",
  borderRadius: 3,
  backgroundColor: "#eee8e0f2",
  color: finish.muted,
  fontSize: "max(11px, 1.04cqw)",
  lineHeight: 1.3,
});
export const bank = style({
  vars: { [diameter]: "6.18cqw", [labelSize]: "max(10px, 1cqw)", [labelGap]: ".25cqw" },
  "@media": {
    [compact]: {
      vars: { [diameter]: "13.25cqw", [labelSize]: "max(10px, 2.45cqw)", [labelGap]: "4px" },
    },
  },
});
