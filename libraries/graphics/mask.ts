import { boolean, choice, input, instruments, node, output, texture, ui, type Picture, setting, typeOf } from "@gemma/core";
import { levels, monitors } from "./monitor.ts";
import { later, toneOf, tonesOf } from "./pass.ts";
import { channels, laid } from "./pixels.ts";
import { foreseePass, pass } from "./shading.ts";

const code = (level: string, invert: boolean) => `input image: texture;
input mask: texture;
${laid}
fn draw(at: vec2f) -> vec4f {
  let c = laid(mask, at);
  let level = saturate(${level});
  return textureLoad(image, vec2i(at), 0) * ${invert ? "(1 - level)" : "level"};
}`;

export default node({
  name: "Mask", accent: "#ff9ec4",
  description: "Keep the part of a picture that a mask covers",
  tags: ["matte", "alpha", "luminance", "luma", "stencil", "reveal", "wipe", "invert", "cut out", "picture", "track matte", "inside", "shape", "clip"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <rect x="1.8" y="2.6" width="14.4" height="12.8" rx="1.2" stroke-dasharray="2.2 2"/>
    <circle cx="9" cy="9" r="3.9" fill="currentColor"/>
  </svg>`,
  settings: { channel: setting(choice(...channels), "Alpha") },
  inputs: {
    image: input(texture(), null, "The picture to cut out."),
    mask: input(texture(), null, "The picture whose solid or bright parts are kept."),
    invert: input(boolean({ names: ["Keep", "Cut out"] }), false, "Cuts out what the mask covers instead of keeping it."),
  },
  outputs: { image: output(texture(), "The cut-out picture.") },
  execute({ image, mask, invert, channel }) {
    if (image === null || !typeOf("mask")) return { image };
    const colored = channel === "Alpha" ? "c.a" : undefined;
    foreseePass(() => tonesOf(colored).flatMap(level => [true, false].map(invert => code(level, invert))));
    if (mask === null || invert === null) return null;
    return { image: later(image, [mask], () => pass(code(toneOf(mask, colored), invert), { image, mask }).image) };
  },
  display(context) {
    const { image, mask } = context.ports, invert = instruments.sample(context, "invert") ?? false;
    const view = (cutter: Picture) => instruments.faultOf(cutter) ? cutter : levels(cutter, (image.value ?? cutter), { ...context.config, invert });
    return [
      monitors(context, { image: image.value, mask: mask.value && view(mask.value) }),
      ui.select("invert"),
      ui.select("channel"),
    ];
  },
});
