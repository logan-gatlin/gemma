import { input, instruments, node, number, output, typeOf, ui, vector } from "@gemma/core";
import { filled } from "@gemma/core/internal.ts";
import { aim, beam, lit, panel } from "./light-dial.ts";
import { lightShape } from "./shapes.ts";

export default node({
  name: "Lamp",
  description: "Light a scene from a place, in a cone or to all sides",
  tags: ["light", "3d", "lighting", "point light", "spot light", "spotlight", "bulb", "cone", "shadows"],
  accent: "#ffcc77",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6.4 11.6a4.6 4.6 0 1 1 5.2 0v1.6H6.4zM7 15.8h4M9 13v-3.6M7.4 7.6 9 9.4l1.6-1.8"/>
  </svg>`,
  inputs: ({ cone, shadows }) => ({
    position: input(vector(3), [0, 300, 300], "Where the lamp stands."),
    cone: input(number({ min: 1, max: 360, unit: "°" }), 55, "How wide the light spreads, in degrees; 360 shines to all sides."),
    ...lit(!!shadows, Number(cone) < 360 || typeOf("cone") !== undefined),
    size: input(number({ min: 0 }), 40, "How large the lamp itself is; a larger one makes softer shadow edges."),
  }),
  outputs: { light: output(lightShape, "The light, for Render.") },
  execute({ inputs }) {
    if (!filled(inputs)) return null;
    const { position, cone } = inputs;
    return { light: { ...beam(inputs), position, cone } };
  },
  actions: { aim: event => aim(event) },
  display: context => [
    ui.vector("position", ["X", "Y", "Z"], { step: 1 }),
    ui.number("cone", { step: 1 }),
    ...panel(context, { step: 1 }, (instruments.sample(context, "cone") ?? 0) >= 360),
  ],
});
