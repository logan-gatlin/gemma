import { components, instruments, rgb, union, variadic, vector } from "@gemma/core";

function weightedInputs(inputs, weights, prefix = "in", binding = "weights") {
  const active = [];
  let total = 0;
  for (const [key, value] of Object.entries(inputs)) {
    if (value === null || !key.startsWith(prefix)) continue;
    const suffix = key.slice(prefix.length);
    if (!/^(0|[1-9][0-9]*)$/.test(suffix)) continue;
    const port = binding + "." + key;
    const weight = Object.hasOwn(inputs, port) ? inputs[port] : weights[key] ?? 1;
    if (weight === null) continue;
    if (weight < 0 || !Number.isFinite(total + weight))
      throw RangeError("Expected non-negative weights with a finite sum");
    active.push({ key, value, weight });
    total += weight;
  }
  return active.map(({ key, value, weight }) => ({
    key, value, share: total ? weight / total : 1 / active.length,
  }));
}

function carriesAlpha(shape) {
  return shape.length === 4 || shape.tuple?.length === 4 || shape.union?.some(carriesAlpha);
}

export default {
  housing: "console",
  name: "Mix",
  config: { weights: {} },
  validate({ config: { weights } }) {
    if (
      !weights || typeof weights !== "object" ||
      !Object.values(weights).every((w) => Number.isFinite(w) && w >= 0) ||
      !Number.isFinite(Object.values(weights).reduce((sum, w) => sum + w, 0))
    ) {
      throw RangeError("Expected non-negative weights with a finite sum");
    }
  },
  inputs: { in: variadic(union(vector(3), vector(4)), { weights: "weights" }) },
  outputs({ shapes, connected }) {
    if (!Object.keys(shapes).length) return {};
    const alpha = connected.some(name => name.startsWith("in") && carriesAlpha(shapes[name]));
    return { mean: alpha ? components("r", "g", "b", "a") : rgb() };
  },
  labels: { inputs: { in: "Color" }, outputs: { mean: "Mixed" } },
  execute({ inputs, config, hasOutput }) {
    const active = weightedInputs(inputs, config.weights);
    if (!active.length) return null;
    const mean = [0, 0, 0];
    const rgba = hasOutput("mean.a");
    let alpha = 0;
    for (const { value, share } of active) {
      const contribution = share * (value[3] ?? 1);
      alpha += contribution;
      for (let i = 0; i < 3; i++) mean[i] += value[i] * contribution;
    }
    if (rgba) {
      if (alpha > 0) for (let i = 0; i < 3; i++) mean[i] /= alpha;
      mean.push(alpha);
    }
    return { mean };
  },
  display: ({ ports }) => [Object.keys(ports).length
    ? instruments.channels("mean", { hex: false }) : instruments.unlit()],

  description: "Blend RGB and RGBA colors",
  tags: ["average", "blend", "weights", "vector", "color", "alpha", "rgba"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="currentColor">
    <path d="M1.8 3h14.4M1.8 9h14.4M1.8 15h14.4" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>
    <circle cx="5" cy="3" r="2.5"/>
    <circle cx="13" cy="9" r="2.5"/>
    <circle cx="7" cy="15" r="2.5"/>
  </svg>`,
  accent: "#bf9bff",
};
