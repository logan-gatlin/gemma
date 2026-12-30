import type { Several, Vector2, Vector3, Vector4 } from "@gemma/core";
import { field, plate } from "@gemma/ui";

type Row = {
  /** One number of the vector. */
  in: Several<number | null, 2>;
};
type Result = {
  /** All components as one vector, from top to bottom. */
  value: Vector2 | Vector3 | Vector4 | null;
};

export default class Vector {
  static meta = {
    name: "Vector",
    description: "Combine two, three or four numbers into a vector",
    tags: ["components", "combine xyz", "position", "coordinates", "xy", "xyz", "xyzw"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M2 3v12h12M2 15L15 2M9 2h6v6"/>
    </svg>`,
    accent: "#ffc476",
  };
  in = [0, 0];

  execute(given: readonly Row[]): Result[] {
    return given.map(({ in: parts }) => {
      const [x, y, z, w] = parts;
      if (x == null || y == null || parts.includes(null)) return { value: null };
      if (parts.length === 2) return { value: [x, y] };
      if (z == null) return { value: null };
      if (parts.length === 3) return { value: [x, y, z] };
      return { value: w == null || parts.length !== 4 ? null : [x, y, z, w] };
    });
  }

  display({ in: parts }: Row) {
    const panel = field("in", { step: 1 }).ports({ output: "value", label: "Vector" });
    parts.forEach((_, i) => panel.ports({ input: "in" + i, label: "XYZW"[i] }));
    if (parts.length >= 4) panel.hide("in");
    return plate(panel);
  }
}
