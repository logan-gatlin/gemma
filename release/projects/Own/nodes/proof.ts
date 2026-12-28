import { input, node, number, optional, texture, write } from "@gemma/core";
import { drawing } from "@gemma/graphics";
import { field, plate } from "@gemma/ui";
import { byte } from "../byte.ts";

export default node({
  name: "Proof",
  inputs: { total: input(optional(number()), null), image: input(optional(texture()), null), map: input(optional(texture()), null) },
  outputs: {},
  execute({ total, image, map }) {
    if (total && image && map && drawing.length === 0) write("proof.txt", String(byte(total)));
    return {};
  },
  display: () => plate(field("total")),
});
