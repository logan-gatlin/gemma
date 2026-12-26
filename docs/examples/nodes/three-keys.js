import { boolean, instruments, output, ui, setting } from "@gemma/core";

export default {
  name: "Three Keys",
  description: "What a key can do to a setting",
  accent: "#ffcf6b",
  settings: { down: setting(boolean(), false), on: setting(boolean(), false) },
  outputs: {
    down: output(boolean(), "Whether the first key is held down."),
    on: output(boolean(), "What the other two keys set."),
  },
  execute: ({ config: { down, on } }) => ({ down, on }),
  display: () => [
    instruments.springKeys([
      [ui.hold("down"), "Hold"],
      [ui.flip("on"), "Flip"],
      [ui.set("on", false), "Off"],
    ]),
    ui.readout({ output: "down" }),
    ui.readout({ output: "on" }),
  ],
};
