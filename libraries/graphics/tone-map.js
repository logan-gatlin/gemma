import { choice, input, instruments, number, texture, ui } from "@gemma/core";
import { pass } from "./pass.js";

const modes = ["Soft", "Clip"];
const code = `fn draw(at: vec2f) -> vec4f {
  let c = textureLoad(image0, vec2i(at), 0);
  let light = max(c.rgb, vec3f(0)) / max(c.a, 1e-5) * exp2(settings.exposure);
  let mapped = select(light, light / (1.0 + light), settings.soft > 0.0);
  return vec4f(mapped * c.a, c.a);
}`;

export default {
  name: "Tone Map",
  description: "Make a picture brighter or darker by stops, and bring light above white back into view",
  tags: ["hdr", "exposure", "film", "light", "render", "reinhard"],
  accent: "#ffcc77",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5">
    <circle cx="9" cy="9" r="7"/><path d="M2 9h14M4 13l10-8"/>
  </svg>`,
  inputs: { image: texture(), exposure: input(number(), 0) },
  outputs: { image: texture() },
  config: { mode: modes[0] },
  validate: { mode: choice(...modes) },
  pixels: ["image"],
  execute({ config, inputs: { image, exposure } }) {
    if (!image || exposure == null) return null;
    const { width, height } = image.texture;
    return { image: pass({ width, height, images: [image], code,
      settings: { exposure: Math.max(-32, Math.min(32, exposure)), soft: Number(config.mode === "Soft") } }) };
  },
  display({ ports, output }) {
    return [
      ui.ports(instruments.picturePanel(output("image"), instruments.lacking(ports) ?? "—"), { input: "image", output: "image" }),
      ui.number("exposure", { unit: "EV", step: 0.25, min: -32, max: 32 }),
      instruments.bank("mode", modes),
    ];
  },
};
