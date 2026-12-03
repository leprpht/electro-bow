import { style } from "@vanilla-extract/css";
import dialFace from "../assets/granular/dial.jpg";

export const control = style({
  position: "relative",
  display: "flex",
  flexDirection: "column",
  alignItems: "center",
  justifyContent: "center",
  minWidth: 0,
  gap: "var(--label-gap)",
  width: "100%",
});
export const label = style({
  color: "#f6ddaf",
  fontSize: "var(--label-size)",
  fontFamily: 'Georgia, "Times New Roman", serif',
  fontWeight: 600,
  fontStyle: "italic",
  lineHeight: 1.05,
  whiteSpace: "nowrap",
  textShadow: "0 1px 2px #000",
});
export const dial = style({
  position: "relative",
  width: "var(--diameter)",
  aspectRatio: "1",
  borderRadius: "50%",
  selectors: { "&:focus-within": { outline: "1px solid #f2d5a8", outlineOffset: "3px" } },
});
export const tick = style({
  pointerEvents: "none",
  position: "absolute",
  inset: "-3%",
  borderRadius: "50%",
  "::before": {
    content: '""',
    position: "absolute",
    left: "49%",
    top: 0,
    height: "5.1%",
    width: "1.8%",
    background: "linear-gradient(#fff0cc,#bd8d5c)",
    boxShadow: "0 1px 2px #000",
  },
});
export const rotor = style({
  position: "absolute",
  inset: "6%",
  borderRadius: "50%",
  pointerEvents: "none",
  backgroundImage: `url(${dialFace})`,
  backgroundSize: "107.7% 107.7%",
  backgroundPosition: "center",
  boxShadow: "0 0 0 1px #46321e, 0 2px 6px #000",
});
export const input = style({
  position: "absolute",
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
  transform: "translate(-50%, -22%)",
  padding: "0 0.4em",
  borderRadius: "3px",
  color: "#f8e6c6",
  background: "#191410",
  fontSize: "max(11px, 1.15cqw)",
  lineHeight: 1.15,
  whiteSpace: "nowrap",
  pointerEvents: "none",
  opacity: 0,
  selectors: {
    [`${control}:hover &, ${control}:focus-within &, ${control}[data-dragging] &`]: { opacity: 1 },
  },
});
