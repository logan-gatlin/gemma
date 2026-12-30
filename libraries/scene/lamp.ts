import type { Color, Degrees, Names, Percent, Span, Range, Vector3 } from "@gemma/core";
import { field } from "@gemma/ui";
import { beam, Source, panel } from "./light-dial.ts";
import type { Light } from "./shapes.ts";

type Row = {
  /** Where the lamp stands. */
  position: Vector3 | null;
  /** How wide the light spreads, in degrees; 360 shines to all sides. */
  cone: Degrees<1, 360> | null;
  /** The compass direction the light comes from, in degrees. */
  rotation: Degrees | null;
  /** How high the light stands, in degrees; 90 is straight above. */
  tilt: Degrees | null;
  /** How bright the light is, where 1 is normal. */
  intensity: Percent<0> | null;
  /** The color of the light. */
  color: Color | null;
  /** Whether things cast shadows in this light. */
  shadows: boolean & Names<["No shadows", "Shadows"]> | null;
  /** How finely the shadows are drawn; less is coarser and faster. */
  shadowDetail: Percent & Span<0, 1> | null;
  /** How large the lamp itself is; a larger one makes softer shadow edges. */
  size: Range<0> | null;
};

type Result = {
  /** The light, for Render. */
  light: Light | null;
};

export default class Lamp extends Source {
  static meta = {
    name: "Lamp",
    description: "Light a scene from a place, in a cone or to all sides",
    tags: ["light", "3d", "lighting", "point light", "spot light", "spotlight", "bulb", "cone", "shadows"],
    accent: "#ffcc77",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M6.4 11.6a4.6 4.6 0 1 1 5.2 0v1.6H6.4zM7 15.8h4M9 13v-3.6M7.4 7.6 9 9.4l1.6-1.8"/>
    </svg>`,
  };
  position: Vector3 = [0, 300, 300];
  cone: Degrees<1, 360> = 55;
  size: Range<0> = 40;

  execute(given: readonly Row[]): Result[] {
    return given.map(row => {
      const { position, cone } = row, light = beam(row);
      return { light: light && position && cone !== null ? { ...light, position, cone } : null };
    });
  }

  display(given: Row) {
    return panel(given, field("position", { step: 1 }), field("cone", { step: 1 }));
  }
}
