import { input, output, setting, texture, vector } from "@gemma/core";
import { node } from "@gemma/core/internal.ts";
import { eyeOf } from "./depth.ts";
import { file } from "./depth-model.ts";
import { face, home, looked } from "./depth-face.ts";

export const eye = eyeOf({
  name: "Find Depth", file, what: "Depth Anything V2 Small", by: "By Lihe Yang and others", licence: "Apache 2.0 licence", module: new URL("./depth-model.ts", import.meta.url).href,
});

export default node({
  name: "Find Depth",
  description: "Find what is near and what is far in any picture",
  tags: ["depth map", "depth camera", "distance", "3d", "relief", "z depth", "depth estimation", "monocular", "kinect", "near", "far", "fog", "camera", "video", "photo", "parallax", "depth anything"],
  accent: "#7fd3ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <path d="M7.4 2h8.6v6.4" stroke-opacity=".45"/><path d="M4.7 4.7h8.6v6.6" stroke-opacity=".7"/><rect x="2" y="7.4" width="8.6" height="8.6" fill="currentColor"/>
  </svg>`,
  downloads: eye.parts,
  settings: { view: setting(vector(2), home) },
  inputs: { image: input(texture(), null, "The picture to look into.") },
  outputs: {
    image: output(texture(), "The picture this map belongs to."),
    depthMap: output(texture(), "The guessed distance of each pixel, not in real units: 500 is the nearest part and 5000 the farthest."),
  },
  async execute({ image, view }, last) {
    return looked({ image, view }, last, eye);
  },
  display: (given, last) => face(given, last, eye),
});
