import { input, number, output } from "@gemma/core";
import { actions, aimed, beam, casts, panel } from "./light-dial.js";
import { lightShape } from "./shapes.js";

const widest = 90;

export default {
  name: "Sun",
  description: "Light a scene from one side, as from far away",
  tags: ["light", "3d", "lighting", "directional light", "daylight", "sunlight", "shadows", "sunset"],
  accent: "#ffcc77",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <circle cx="9" cy="9" r="3.6"/><path d="M9 1v2M9 15v2M1 9h2M15 9h2M3 3l1.5 1.5M13.5 13.5 15 15M3 15l1.5-1.5M13.5 4.5 15 3"/>
  </svg>`,
  inputs: { ...aimed, size: input(number(), 3, "How large the sun looks in the sky, in degrees; a larger one makes softer shadow edges.") },
  when: { shadowDetail: casts },
  outputs: { light: output(lightShape, "The light, for Render.") },
  execute: ({ inputs }) => Object.values(inputs).includes(null) ? null : { light: beam({ ...inputs, size: Math.min(widest, inputs.size) }) },
  actions,
  display: context => panel(context, { unit: "°", max: widest }),
};
