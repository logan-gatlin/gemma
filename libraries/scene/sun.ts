import type { Color, Degrees, Names, Percent, Span } from "@gemma/core";
import { beam, Source, panel } from "./light-dial.ts";
import type { Light } from "./shapes.ts";

type Row = {
  /** The compass direction the light comes from, in degrees. */
  rotation: Degrees;
  /** How high the light stands, in degrees; 90 is straight above. */
  tilt: Degrees;
  /** How bright the light is, where 1 is normal. */
  intensity: Percent<0>;
  /** The color of the light. */
  color: Color;
  /** Whether things cast shadows in this light. */
  shadows: boolean & Names<["No shadows", "Shadows"]>;
  /** How finely the shadows are drawn; less is coarser and faster. */
  shadowDetail: Percent & Span<0, 1>;
  /** How large the sun looks in the sky, in degrees; a larger one makes softer shadow edges. */
  size: Degrees<0, 90>;
};

type Result = {
  /** The light, for Render. */
  light: Light;
};

export default class Sun extends Source {
  static meta = {
    name: "Sun",
    description: "Light a scene from one side, as from far away",
    tags: ["light", "3d", "lighting", "directional light", "daylight", "sunlight", "shadows", "sunset"],
    accent: "#ffcc77",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
      <circle cx="9" cy="9" r="3.6"/><path d="M9 1v2M9 15v2M1 9h2M15 9h2M3 3l1.5 1.5M13.5 13.5 15 15M3 15l1.5-1.5M13.5 4.5 15 3"/>
    </svg>`,
  };
  size: Degrees<0, 90> = 3;

  execute(row: Row): Result {
    return { light: beam(row) };
  }

  display(given: Partial<Row>) {
    return panel(given);
  }
}
