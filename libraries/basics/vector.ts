import type { Several } from "@gemma/core";
import { field, plate } from "@gemma/ui";

type Row<T> = {
  /** One number of the vector. */
  in: T;
};
type Result<T> = {
  /** All components as one vector, from top to bottom. */
  value: T;
};

export default class Vector<T extends Several<number, 2>> {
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

  execute({ in: parts }: Row<T>): Result<T> {
    if (parts.length < 2 || parts.length > 4) throw "A vector needs two, three or four numbers";
    return { value: parts };
  }

  display({ in: parts }: Partial<Row<T>>) {
    const panel = field("in", { step: 1 }).ports({ output: "value", label: "Vector" });
    parts?.forEach((_, i) => panel.ports({ input: "in" + i, label: "XYZW"[i] }));
    if (parts && parts.length >= 4) panel.hide("in");
    return plate(panel);
  }
}
