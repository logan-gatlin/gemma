import { gp, input, number, output, ui } from "@gemma/core";

const width = 212, height = 110, x = width / 2, y = height / 2, r = 38;

function lightOn(phase) {
  const bulge = Math.cos(2 * Math.PI * phase), growing = phase < 0.5;
  const rim = `A${r} ${r} 0 0 ${growing ? 1 : 0} ${x} ${y + r}`;
  const inner = `A${Math.abs(bulge) * r} ${r} 0 0 ${bulge < 0 === growing ? 1 : 0} ${x} ${y - r}`;
  return `M${x} ${y - r}${rim}${inner}Z`;
}

function sky(phase) {
  return gp.canvas(({ draw }) => {
    draw.rect(0, 0, width, height, { radius: 8, fill: gp.linear("#0d1630", "#33457c") });
    draw.circle(x, y, r, { fill: "#1b2645" });
    if (phase !== null) draw.path(lightOn(phase), { fill: "#f6ecd0" });
  }, { width, height });
}

export default {
  name: "Moon",
  description: "How much of the moon is lit",
  accent: "#f6ecd0",
  inputs: {
    phase: input(number({ span: [0, 1] }), 0.12, "0 is new moon, 0.5 is full moon, 1 is new too."),
  },
  outputs: { lit: output(number(), "The part that is lit, from 0 to 1.") },
  execute({ inputs: { phase } }) {
    if (phase === null) return null;
    return { lit: 0.5 - 0.5 * Math.cos(2 * Math.PI * phase) };
  },
  display({ ports }) {
    const { value } = ports.phase;
    const phase = value === null ? null : value - Math.floor(value);
    return [
      ui.ports(ui.fixed(width, height, sky(phase)), { output: "lit" }),
      ui.number("phase", { min: 0, max: 1, step: 0.01 }),
    ];
  },
};
