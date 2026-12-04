import { style } from "@vanilla-extract/css";
import { compact, finish, keyboardFocus, legend } from "./finish.css";

/** Both the pilot light and lever read the button's existing aria-checked
 * attribute, including changes sent by the host while the editor is open. */
export const plate = style({
  ...legend,
  width: "10.5cqw",
  height: "11.1cqw",
  fontSize: "max(12px, 1.32cqw)",
  borderRadius: "1.1cqw",
  border: `1px solid ${finish.edge}`,
  background: "linear-gradient(130deg, #ded8d155, #fcf8f380)",
  boxShadow: "0 1px 0 #fff, inset 0 1px 2px #92857866, inset 1px -1px 1px #fff",
  ":focus-visible": keyboardFocus,
  "@media": { [compact]: { width: 154, height: 39, fontSize: 12, borderRadius: 7 } },
});

export const mechanism = style({
  width: "5.2cqw",
  height: "4.65cqw",
  "@media": { [compact]: { width: 40, height: 32 } },
});
export const socket = style({
  position: "absolute",
  left: "7%",
  top: "23%",
  width: "56%",
  aspectRatio: "1",
  borderRadius: "50%",
  background: finish.chrome,
  border: "1px solid #85786a",
  boxShadow: "inset 0 1px 1px white, 0 1px 0 white, .1cqw .24cqw .3cqw #51433555",
  "::before": {
    content: '""',
    position: "absolute",
    inset: "13%",
    borderRadius: "50%",
    background:
      "radial-gradient(circle, #29241f 37%, #766b5b 47%, #40382f 58%, #e2dacf 65%, #9c9184 84%)",
  },
});

export const bat = style({
  position: "absolute",
  zIndex: 1,
  left: "22%",
  top: "-2%",
  width: "25%",
  height: "67%",
  borderRadius: "45% 45% 40% 40% / 19% 19% 32% 32%",
  border: "1px solid #918679",
  background: "linear-gradient(90deg, #968a7e, #d6cec3 24%, #f9f6f0 45%, #beb5a9 67%, #84796b)",
  boxShadow: ".12cqw .12cqw .2cqw #51463b60",
  transformOrigin: "50% 80%",
  transform: "rotate(190deg) scaleY(.95)",
  "::before": {
    content: '""',
    position: "absolute",
    inset: "-4% -4% 58%",
    borderRadius: "50%",
    background: "radial-gradient(ellipse at 38% 30%, #fff 6%, #e3ddd5 45%, #92877b 82%)",
  },
  selectors: { [`${plate}[aria-checked=true] &`]: { transform: "rotate(12deg)" } },
});

export const lamp = style({
  position: "absolute",
  right: 0,
  top: "47%",
  width: "20%",
  aspectRatio: "1",
  borderRadius: "50%",
  background: "radial-gradient(circle at 38% 28%, #eee4d6, #c0ab94 47%, #94806d)",
  boxShadow: "0 0 0 1px #a59889, 0 1px 1px 1px #fff",
  selectors: {
    [`${plate}[aria-checked=true] &`]: {
      background: "radial-gradient(circle at 40% 37%, #fffde0 12%, #ffcf69 50%, #e98226 85%)",
      boxShadow: "0 0 0 1px #b56934, 0 0 .85cqw #ffb456a6",
    },
  },
});
