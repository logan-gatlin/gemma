import type { Picture } from "@gemma/core";
import { field, plate } from "@gemma/ui";

type Row = { light: number | null };
type Result = { image: Picture };

export default class Square {
  static meta = { name: "Square" };
  light = 0.8;

  execute(given: readonly Row[]): Result[] {
    return given.map(({ light }) => ({ image: { width: 32, height: 32, data: new Uint8Array(4096).fill(255 * (light ?? 0)) } }));
  }

  display() { return plate(field("light")); }
}
