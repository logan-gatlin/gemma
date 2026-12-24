import { any, array, instruments, integer, mapLength, number, ui, withGaps } from "@gemma/core";

const maxItems = 16 * 1024 * 1024;
const bounds = { min: 1, max: 0xffffffff };

function outputLength(size, copies) {
  const total = size * copies;
  return copies === 1 || total <= maxItems ? total : "*";
}

export default {
  name: "Repeat",
  config: { copies: 2 },
  validate: { copies: integer(bounds) },
  inputs: { samples: array(any()) },
  outputs: ({ shapes, config, connected }) => ({
    repeated: connected.includes("samples")
      ? mapLength(shapes.samples, n => outputLength(n, config.copies))
      : array(number()),
  }),
  execute({ inputs: { samples }, config: { copies } }) {
    if (samples === null) return null;
    if (copies === 1) return { repeated: samples };
    const size = outputLength(samples.length, copies);
    if (size === "*") return null;
    const repeated = new Array(size);
    for (let i = 0; i < samples.length; ++i)
      repeated.fill(samples[i], i * copies, (i + 1) * copies);
    return { repeated: withGaps(repeated) };
  },
  display({ ports, config }) {
    const samples = ports.samples.value;
    const fault = samples && outputLength(samples.length, config.copies) === "*" ? "Too many copies" : null;
    const tiles = instruments.copies(samples, config.copies, fault);
    return [
      ui.ports(tiles, { input: "samples", output: "repeated" }),
      ui.integer("copies", { label: "Copies", precise: true, ...bounds }),
    ];
  },

  description: "Duplicate each item in a list",
  tags: ["array", "vector", "copy", "samples"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.7">
    <path d="M6.85 6.85H3q-1.15 0-1.15 1.15v7q0 1.15 1.15 1.15h7q1.15 0 1.15-1.15v-3.85"/>
    <rect x="6.85" y="1.85" width="9.3" height="9.3" rx="1.15"/>
  </svg>`,
  accent: "#55d9c1",
};
