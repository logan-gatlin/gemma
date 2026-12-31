import type { Picture } from "@gemma/core";
import { field, plate } from "@gemma/ui";

type Row = { light: number };
type Result = { image: Picture };

export default class Square {
  static meta = { name: "Square" };
  light = 0.8;

  execute({ light }: Row): Result {
    return { image: { width: 32, height: 32, data: new Uint8Array(4096).fill(255 * light) } };
  }

  display() { return plate(field("light")); }
}
