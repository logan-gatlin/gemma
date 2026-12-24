import { choice, input, instruments, string, ui } from "@gemma/core";
import { sampling, shaderShape, standard, surfaceType } from "./material.js";

const validation = {
  suffix: `${surfaceType}
@compute @workgroup_size(1) fn gemmaRender() {
  let rgb: vec3f = shade(Surface());
}`,
  hint: "Expected fn shade(s: Surface) -> vec3f",
};

export default {
  name: "Surface Shader",
  description: "Write a WGSL function for the color of a visible surface",
  tags: ["material", "wgsl", "gpu", "render", "shader", "code"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M5.5 4.5 1.5 9l4 4.5M12.5 4.5l4 4.5-4 4.5M11 2 7 16"/>
  </svg>`,
  inputs: { source: input(string(), standard) },
  config: { aa: "9×" },
  validate: { aa: choice(...sampling) },
  outputs: { shader: shaderShape },
  labels: { inputs: { source: "WGSL code" } },
  execute({ inputs: { source }, config: { aa } }) {
    return source == null ? null : { shader: { source: source.trim() || standard, aa } };
  },
  display: context => [ui.ports(instruments.program(context, "source", validation), { output: "shader" })],
};
