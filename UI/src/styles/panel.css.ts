import { globalStyle, style } from "@vanilla-extract/css";
import metal from "../assets/granular/texture.jpg";

globalStyle("#root", { minHeight: "100vh", display: "grid", placeItems: "center" });
export const shell = style({
  position: "relative",
  width: "min(100%, 159.88vh)",
  aspectRatio: "1586/992",
  containerType: "inline-size",
  borderRadius: "2.4% / 3.8%",
  display: "flex",
  flexDirection: "column",
  isolation: "isolate",
  border: "3px ridge #be966a",
  color: "#efd5b0",
  userSelect: "none",
  backgroundColor: "#1a1713",
  backgroundImage: `radial-gradient(ellipse at 50% 30%,transparent 35%,#05040255 100%), url(${metal})`,
  boxShadow:
    "inset 0 0 0 2px #251d17,inset 0 0 0 4px #b78958,inset 0 0 0 6px #49311d,inset 0 0 0 8px #0e0b09,0 0 0 1px #000",
});
