import { input, instruments, number, output, texture, ui } from "@gemma/core";
import { pass } from "@gemma/graphics";

const code = `
fn draw(at: vec2f) -> vec4f {
  let color = look(image, at);
  return vec4f(color.rgb * light, color.a);
}`;

export default {
  name: "Dim",
  description: "The same picture with less light",
  accent: "#6db8ff",
  inputs: {
    image: input(texture(), null, "The picture to darken."),
    light: input(number(), 0.5, "How much light is left, from 0 to 1."),
  },
  outputs: { image: output(texture(), "The darker picture.") },
  execute({ inputs: { image, light } }) {
    if (!image || light === null) return null;
    return { image: pass({ size: image, inputs: { image, light }, code }) };
  },
  display({ output }) {
    const panel = instruments.picturePanel(output("image"));
    return [
      ui.ports(panel, { input: "image", output: "image" }),
      ui.number("light", { min: 0, max: 1, step: 0.01 }),
    ];
  },
};
