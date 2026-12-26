import { gp, instruments, output, string, ui, setting } from "@gemma/core";

const size = { width: 212, height: 64 };

function plate(name) {
  const metal = instruments.face(size.width, size.height, ({ draw, screw, cast }) => {
    const fill = gp.linear("#f1d28b", "#b98a3c");
    draw.rect(1, 1, size.width - 2, size.height - 4, { radius: 6, fill, shadow: cast(2) });
    for (const x of [12, size.width - 12]) screw(x, size.height / 2 - 1);
  });
  const words = gp.text(name || "Your name").absolute().inset(0).center().top(-3)
    .fontFamily("Noto Sans").fontSize(22).color(name ? "#4a3210" : "#8d6a2c")
    .edit("name");
  return metal.child(words);
}

export default {
  name: "Name Plate",
  description: "A text that is typed right where it stands",
  accent: "#e2b45c",
  settings: { name: setting(string(), "Ada") },
  outputs: { name: output(string(), "What stands on the plate.") },
  execute: ({ config }) => ({ name: config.name }),
  display: ({ config }) => [
    ui.ports(ui.fixed(size.width, size.height, plate(config.name)), { output: "name" }),
  ],
};
