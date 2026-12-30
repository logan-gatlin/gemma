import { write, type Picture } from "@gemma/core";
import { ellipse } from "@gemma/graphics";
import { field, plate } from "@gemma/ui";
import { byte } from "../byte.ts";

type Row = { total?: number | null; image?: Picture | null; map?: Picture | null };

export default class Proof {
  static meta = { name: "Proof" };

  execute(given: readonly Row[]) {
    return given.map(({ total, image, map }) => {
      if (total && image && map && typeof ellipse === "function") write("proof.txt", String(byte(total)));
      return {};
    });
  }

  display() { return plate(field("total")); }
}
