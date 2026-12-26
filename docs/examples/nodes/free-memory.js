import { freemem, totalmem } from "node:os";
import { number, output, ui } from "@gemma/core";
import { againIn } from "@gemma/core/internal.ts";

export default {
  name: "Free Memory",
  description: "How much memory of this computer is free",
  accent: "#c9a6ff",
  outputs: { share: output(number(), "The free part, from 0 to 1.") },
  async execute() {
    againIn(5);
    return { share: freemem() / totalmem() };
  },
  display({ outputs }) {
    const face = ui.readout(outputs.share ?? "—", { format: "percentage" });
    return [ui.ports(face, { output: "share" })];
  },
};
