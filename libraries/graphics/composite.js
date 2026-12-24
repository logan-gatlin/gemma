import { choice, input, instruments, number, texture, ui } from "@gemma/core";
import { monitors } from "./monitor.js";
import { pass } from "./pass.js";
import { laid } from "./pixels.js";

const blends = {
  Over: "f",
  Add: "f + b",
  Multiply: "front.rgb * back.rgb",
  Screen: "f + b - min(front.rgb, vec3f(front.a)) * min(back.rgb, vec3f(back.a))",
  Overlay: "front.a * back.a * overlay(front.rgb / max(front.a, 1e-5), back.rgb / max(back.a, 1e-5))",
  Lighten: "max(f, b)",
  Darken: "min(f, b)",
  Subtract: "max(b - f, vec3f(0))",
  Difference: "abs(f - b)",
};
const modes = Object.keys(blends);
const code = mode => `${laid}
fn overlay(f: vec3f, b: vec3f) -> vec3f {
  let below = displayRGB(b);
  return linearRGB(below + (2 * displayRGB(f) - 1) * max(min(below, 1 - below), vec3f(0)));
}
fn draw(at: vec2f) -> vec4f {
  let front = laid(image0, at) * settings.opacity;
  let back = laid(image1, at);
  let f = front.rgb * back.a;
  let b = back.rgb * front.a;
  let mixed = ${blends[mode]};
  let apart = front.rgb * (1 - back.a) + back.rgb * (1 - front.a);
  return vec4f(apart + mixed, ${mode === "Add" ? "min(1, front.a + back.a)" : "front.a + back.a - front.a * back.a"});
}`;

export default {
  name: "Composite", accent: "#ff9ec4",
  description: "Lay one picture over another",
  tags: ["over", "merge", "blend", "layer", "add", "multiply", "opacity", "fade", "overlay", "screen", "subtract", "difference", "lighten", "darken", "picture"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <path d="M6 5.6V2h10.2v9h-3.6"/>
    <rect x="1.8" y="5.6" width="10.8" height="10.4" rx="1" fill="currentColor" fill-opacity="0.35"/>
  </svg>`,
  inputs: {
    foreground: texture(), background: texture(),
    opacity: input(number(), 1), mode: input(choice(...modes), "Over"),
  },
  outputs: { image: texture() },
  execute({ inputs: { foreground, background, opacity, mode } }) {
    if (foreground === null) return { image: background };
    if (opacity === null || mode === null) return null;
    const { width, height } = (background ?? foreground).texture;
    return { image: pass({ width, height, images: [foreground, background], code: code(mode),
      settings: { size: [width, height], opacity: Math.max(0, Math.min(1, opacity)) } }) };
  },
  display(context) {
    const { foreground, background } = context.ports;
    return [
      monitors(context, { foreground: foreground.value, background: background.value }),
      instruments.scaleField(context, "opacity", { width: 310, format: "percentage", min: 0, max: 1, span: [0, 1] }),
      ui.select("mode", { options: modes, color: instruments.amber }),
    ];
  },
};
