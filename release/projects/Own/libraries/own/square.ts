import { node, number, output, setting, texture } from "@gemma/core";
import { field, plate } from "@gemma/ui";

export default node({
  name: "Square",
  settings: { light: setting(number(), 0.8) },
  outputs: { image: output(texture()) },
  execute: ({ light }) => ({ image: { width: 32, height: 32, data: new Uint8Array(4096).fill(255 * (light ?? 0)) } }),
  display: () => plate(field("light")),
});
