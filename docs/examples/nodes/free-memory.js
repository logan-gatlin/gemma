import { freemem, totalmem } from "node:os";
import { number, output, ui } from "@gemma/core";

export default {
  name: "Free Memory",
  description: "How much memory of this computer is free",
  accent: "#c9a6ff",
  outputs: { share: output(number(), "The free part, from 0 to 1.") },
  async execute({ againIn }) {
    againIn(5);
    return { share: freemem() / totalmem() };
  },
  display({ output }) {
    const face = ui.readout(output("share") ?? "—", { format: "percentage" });
    return [ui.ports(face, { output: "share" })];
  },
};
