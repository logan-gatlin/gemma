import { color, input, instruments, now, number, output, texture, ui } from "@gemma/core";
import { pass, rgba } from "@gemma/graphics";

const code = `
fn draw(at: vec2f) -> vec4f {
  let far = length(fromMiddle(at));
  let wave = 0.5 + 0.5 * cos(far / 20.0 - time * 6.0);
  return vec4f(toLight(ink).rgb * wave, 1.0);
}`;

export default {
  name: "Ripples",
  description: "Rings that run away from the middle",
  accent: "#6db8ff",
  inputs: {
    speed: input(number(), 1, "How quickly the rings run."),
    ink: input(color(), [0.35, 0.74, 0.95], "The color of the rings."),
  },
  outputs: { image: output(texture(), "The rings.") },
  execute({ inputs: { speed, ink } }) {
    if (speed === null || !ink) return null;
    const time = now() * speed;
    return { image: pass({ size: [640, 400], inputs: { time, ink: rgba(ink) }, code }) };
  },
  display(context) {
    const panel = instruments.picturePanel(context.output("image"));
    return [
      ui.ports(panel, { output: "image" }),
      ui.number("speed", { min: 0, max: 5 }),
      ui.ports(instruments.colorField(context, "ink"), { input: "ink" }),
    ];
  },
};
