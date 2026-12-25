import { boolean, choice, input, instruments, mediaError, texture, ui } from "@gemma/core";
import { levels, monitors } from "./monitor.js";
import { pass } from "./pass.js";
import { channels, laid } from "./pixels.js";

const code = (level, invert) => `${laid}
fn draw(at: vec2f) -> vec4f {
  let mask = laid(image1, at);
  let level = saturate(${level});
  return textureLoad(image0, vec2i(at), 0) * ${invert ? "(1 - level)" : "level"};
}`;

export default {
  name: "Mask", accent: "#ff9ec4",
  description: "Keep the part of a picture that a mask covers",
  tags: ["matte", "alpha", "luminance", "luma", "stencil", "reveal", "invert", "cut out", "picture", "track matte"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <rect x="1.8" y="2.6" width="14.4" height="12.8" rx="1.2" stroke-dasharray="2.2 2"/>
    <circle cx="9" cy="9" r="3.9" fill="currentColor"/>
  </svg>`,
  config: { channel: "Alpha" },
  validate: { channel: choice(...channels) },
  inputs: {
    image: [texture(), "The picture to cut out."],
    mask: [texture(), "The picture whose solid or bright parts are kept."],
    invert: input(boolean(), false, "Cuts out what the mask covers instead of keeping it."),
  },
  outputs: { image: [texture(), "The cut-out picture."] },
  execute({ inputs: { image, mask, invert }, config: { channel }, connected }) {
    if (image === null || !connected.includes("mask")) return { image };
    if (mask === null || invert === null) return null;
    const { width, height } = image.texture, colors = mask.texture.format.startsWith("rgba");
    const level = colors ? channel === "Alpha" ? "mask.a" : "brightnessOf(mask)" : "mask.x";
    return { image: pass({ width, height, images: [image, mask], code: code(level, invert), settings: { size: [width, height] } }) };
  },
  display(context) {
    const { image, mask } = context.ports, invert = instruments.sample(context, "invert") ?? false;
    const view = cutter => mediaError(cutter) ? cutter : levels(cutter, (image.value ?? cutter).texture, { ...context.config, invert });
    return [
      monitors(context, { image: image.value, mask: mask.value && view(mask.value) }),
      ui.select("invert", { labels: ["Keep", "Cut out"] }),
      ui.select("channel", { options: channels }),
    ];
  },
};
