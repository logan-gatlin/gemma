import { input, instruments, texture, ui } from "@gemma/core";

export default {
  name: "Wall",
  description: "Show a picture on a whole monitor",
  accent: "#b7c4ff",
  config: { monitor: "" },
  view: ["monitor"],
  window: { monitor: "monitor" },
  inputs: { image: input(texture(), null, "The picture to show.") },
  display({ ports, windows: { monitors, open } }) {
    const panel = instruments.picturePanel(ports.image.value);
    const keys = monitors.map(({ id, name }) =>
      [ui.window("monitor", id), name, false, { tone: id === open ? "amber" : "white" }]);
    return [
      ui.ports(panel, { input: "image" }),
      keys.length ? instruments.springKeys(keys) : ui.readout("No monitor"),
    ];
  },
};
