import { write, type Picture } from "@gemma/core";
import { ellipse } from "@gemma/graphics";
import { field, plate } from "@gemma/ui";
import { byte } from "../byte.ts";

type Row = { total: number; image: Picture; map: Picture };

export default class Proof {
  static meta = { name: "Proof" };

  execute({ total, image, map }: Row) {
    if (total && image && map && typeof ellipse === "function") write("proof.txt", String(byte(total)));
  }

  display() { return plate(field("total")); }
}
