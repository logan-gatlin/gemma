import { boolean, input, instruments, string, texture, ui } from "@gemma/core";

export default {
  name: "On Air",
  description: "Show a picture to other programs as a camera",
  accent: "#ff8a7a",
  inputs: {
    image: input(texture(), null, "The picture to show."),
    name: input(string(), "Gemma", "What other programs call this camera."),
    on: input(boolean(), false, "Shows the picture while this is on."),
  },
  camera: { name: "name", on: "on" },
  display({ ports }) {
    return [
      ui.ports(instruments.picturePanel(ports.image.value), { input: "image" }),
      ui.textLine("name"),
      ui.row([ui.select("on"), instruments.sendLamp()]),
    ];
  },
};
