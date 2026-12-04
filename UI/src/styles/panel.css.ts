import { style } from "@vanilla-extract/css";
import { compact, diameter, finish, labelGap, labelSize } from "./finish.css";

/** The native constrainer specifies 1586:992. Keep the same coordinate system
 * for layout and use a scrollable stack only in narrow standalone previews. */
export const shell = style({
  width: "min(100%, 159.88vh)",
  aspectRatio: "1586 / 992",
  containerType: "inline-size",
  borderRadius: "2.6% / 4.2%",
  color: finish.ink,
  background: `${finish.grain}, radial-gradient(ellipse at 42% 20%, #faf8f6, #eeebe8 64%, #e1dcd7)`,
  boxShadow: "inset 0 1px 2px #fff, inset 0 -3px 4px #73695f, inset 2px 0 3px #fff",
  "::before": {
    content: '""',
    position: "absolute",
    inset: "0.62cqw",
    borderRadius: "inherit",
    border: "1px solid #b8afa6",
    boxShadow: "0 1px 1px #fff, inset 0 1px 2px #fff",
    pointerEvents: "none",
  },
  "@media": { [compact]: { width: "100%", aspectRatio: "auto", borderRadius: 18 } },
});

/** Lathed reflections stay aligned to the light source in all four corners. */
export const screw = style({
  width: "2.05cqw",
  aspectRatio: "1",
  borderRadius: "50%",
  border: "1px solid #8e8477",
  background: finish.chrome,
  boxShadow:
    "inset 0 1px 1px #fff, inset 0 -2px 2px #675d52, 0 0 0 1px #fff, 0 .23cqw .35cqw #51483c66",
  "::after": {
    content: '""',
    position: "absolute",
    inset: "11%",
    borderRadius: "50%",
    background: finish.chrome,
    transform: "rotate(-18deg)",
    boxShadow: "0 1px 2px #72685b",
  },
  "@media": { [compact]: { width: 12 } },
});

export const rule = style({
  height: 1,
  background: "#827a73",
  boxShadow: finish.engraving,
});

export const wordmark = style({
  fontSize: "3.85cqw",
  fontWeight: 500,
  fontStyle: "italic",
  letterSpacing: ".135em",
  lineHeight: 1,
  textShadow: "0 1px 0 white, 0 -1px 0 #211e1a",
  "@media": { [compact]: { fontSize: "7.4cqw" } },
});

export const flourish = style({ color: finish.copper });

export const signature = style({
  fontSize: "1.35cqw",
  fontStyle: "italic",
  letterSpacing: ".1em",
  color: finish.muted,
  textShadow: finish.engraving,
  "@media": { [compact]: { fontSize: 13 } },
});

export const envelope = style({
  vars: { [diameter]: "10.8cqw", [labelSize]: "max(11px, 1.24cqw)", [labelGap]: ".46cqw" },
  "@media": {
    [compact]: {
      vars: { [diameter]: "14.8cqw", [labelSize]: "max(11px, 2.45cqw)", [labelGap]: "6px" },
    },
  },
});
/** The response bank has four parameters. The reference's three center lamps
 * have no matching telemetry channel, so this row only allocates dial space. */
export const performance = style({
  vars: { [diameter]: "9cqw", [labelSize]: "max(11px, 1.18cqw)", [labelGap]: ".5cqw" },
  "@media": {
    [compact]: {
      vars: { [diameter]: "14.4cqw", [labelSize]: "max(11px, 2.35cqw)", [labelGap]: "5px" },
    },
  },
});
