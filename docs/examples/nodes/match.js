import { boolean, input, output, string, ui } from "@gemma/core";

export default {
  name: "Match",
  description: "Whether a text fits a pattern",
  config: { pattern: "^[a-z]+$" },
  validate: {
    pattern(text) {
      try {
        new RegExp(text);
      } catch {
        throw "This is not a pattern";
      }
    },
  },
  inputs: { text: input(string(), null, "The text to test.") },
  outputs: { fits: output(boolean(), "On when the text fits.") },
  execute({ inputs, config }) {
    if (inputs.text === null) return null;
    return { fits: new RegExp(config.pattern).test(inputs.text) };
  },
  display({ output }) {
    return [
      ui.textLine("pattern"),
      ui.ports(ui.readout(output("fits")), { input: "text", output: "fits" }),
    ];
  },
};
