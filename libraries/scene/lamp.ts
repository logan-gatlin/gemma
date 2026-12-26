import { filled, input, instruments, node, number, output, ui, vector } from "@gemma/core";
import { actions, aimed, beam, casts, panel } from "./light-dial.ts";
import { lightShape } from "./shapes.ts";

const aims = ({ config, connected }: { readonly config: { readonly cone: number }; readonly connected: readonly string[] }) => connected.includes("cone") || config.cone < 360;

export default node({
  name: "Lamp",
  description: "Light a scene from a place, in a cone or to all sides",
  tags: ["light", "3d", "lighting", "point light", "spot light", "spotlight", "bulb", "cone", "shadows"],
  accent: "#ffcc77",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6.4 11.6a4.6 4.6 0 1 1 5.2 0v1.6H6.4zM7 15.8h4M9 13v-3.6M7.4 7.6 9 9.4l1.6-1.8"/>
  </svg>`,
  inputs: {
    position: input(vector(3), [0, 300, 300], "Where the lamp stands."),
    cone: input(number(), 55, "How wide the light spreads, in degrees; 360 shines to all sides."),
    ...aimed,
    size: input(number(), 40, "How large the lamp itself is; a larger one makes softer shadow edges."),
  },
  when: { rotation: aims, tilt: aims, shadowDetail: casts },
  outputs: { light: output(lightShape, "The light, for Render.") },
  execute({ inputs }) {
    if (!filled(inputs)) return null;
    const { position, cone } = inputs;
    return { light: { ...beam(inputs), position, cone: Math.max(1, Math.min(360, cone)) } };
  },
  actions,
  display: context => [
    ui.vector("position", ["X", "Y", "Z"], { step: 1 }),
    ui.number("cone", { unit: "°", min: 1, max: 360, step: 1 }),
    ...panel(context, { step: 1 }, (instruments.sample(context, "cone") ?? 0) >= 360),
  ],
});
