import { choice, input, instruments, number, texture } from "@gemma/core";
import { monitors } from "./monitor.js";
import { pass } from "./pass.js";

const blends = {
  Over: "front + back * (1.0 - front.a)",
  Add: "vec4f(front.rgb + back.rgb, min(1.0, front.a + back.a))",
  Multiply: "front * back + front * (1.0 - back.a) + back * (1.0 - front.a)",
};
const modes = Object.keys(blends);
const code = blend => `fn laid(picture: texture_2d<f32>, at: vec2f) -> vec4f {
  let size = vec2f(textureDimensions(picture));
  let p = floor(at) - trunc((settings.size - size) / 2.0);
  if (any(p < vec2f(0)) || any(p >= size)) { return vec4f(0); }
  return textureLoad(picture, vec2i(p), 0);
}
fn draw(at: vec2f) -> vec4f {
  let front = laid(image0, at) * settings.opacity;
  let back = laid(image1, at);
  return ${blend};
}`;

export default {
  name: "Composite", accent: "#ff9ec4",
  description: "Lay one picture over another",
  tags: ["over", "merge", "blend", "layer", "add", "multiply", "opacity", "fade", "overlay", "picture"],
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
    return { image: pass({ width, height, images: [foreground, background], code: code(blends[mode]),
      settings: { size: [width, height], opacity: Math.max(0, Math.min(1, opacity)) } }) };
  },
  display(context) {
    const { foreground, background } = context.ports;
    return [
      monitors(context, { foreground: foreground.value, background: background.value }),
      instruments.scaleField(context, "opacity", { width: 310, format: "percentage", min: 0, max: 1, span: [0, 1] }),
      instruments.bank("mode", modes),
    ];
  },
};
