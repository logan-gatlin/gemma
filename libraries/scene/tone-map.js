import { choice, input, instruments, number, texture, ui } from "@gemma/core";
import { frameShape, transfer } from "./material.js";
import { pass } from "./pass.js";
import { panelView } from "./preview.js";

const modes = ["Soft", "Clip"];
const code = `${transfer}
fn draw(at: vec2f) -> vec4f {
  let c = textureLoad(image0, vec2i(at), 0);
  let light = max(c.rgb, vec3f(0)) * exp2(settings.exposure);
  let mapped = select(light, light / (1.0 + light), settings.soft > 0.0);
  return vec4f(displayRGB(mapped) * c.a, c.a);
}`;

export default {
  name: "Tone Map",
  description: "Expose a linear frame in stops and convert it to an sRGB picture",
  tags: ["hdr", "exposure", "film", "light", "render", "reinhard"],
  accent: "#ffcc77",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5">
    <circle cx="9" cy="9" r="7"/><path d="M2 9h14M4 13l10-8"/>
  </svg>`,
  inputs: { frame: frameShape, exposure: input(number(), 0) },
  labels: { inputs: { frame: "Raw frame" } },
  outputs: { image: texture() },
  config: { mode: modes[0] },
  validate: { mode: choice(...modes) },
  pixels: ["image"],
  execute({ config, inputs: { frame, exposure } }) {
    if (!frame || exposure == null) return null;
    const { width, height } = frame.color.texture;
    return { image: pass({ width, height, images: [frame.color], code,
      settings: { exposure: Math.max(-32, Math.min(32, exposure)), soft: Number(config.mode === "Soft") },
      preview: panelView }) };
  },
  display({ ports, output }) {
    return [
      ui.ports(instruments.picturePanel(output("image"), instruments.lacking(ports) ?? "—"), { input: "frame", output: "image" }),
      ui.number("exposure", { unit: "EV", step: 0.25, min: -32, max: 32 }),
      instruments.bank("mode", modes),
    ];
  },
};
