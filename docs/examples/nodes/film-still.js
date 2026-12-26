import { input, instruments, number, output, string, texture, ui } from "@gemma/core";
import { openFilm } from "@gemma/core/internal.ts";

export default {
  name: "Film Still",
  description: "One picture out of a film",
  accent: "#6db8ff",
  inputs: {
    file: input(string(), "", "The path of the film."),
    moment: input(number({ unit: "s" }), 1, "Which moment to show, in seconds."),
  },
  outputs: { image: output(texture(), "The picture at this moment.") },
  execute({ file, moment }) {
    if (!file || moment === null) return null;
    const film = openFilm(file);
    return { image: film && film.show(moment) };
  },
  display({ outputs }) {
    const film = { filters: [["Films", ["mp4", "mov", "webm"]]] };
    return [
      ui.ports(instruments.picturePanel(outputs.image), { output: "image" }),
      ui.textLine("file", { press: ui.file("file", film) }),
      ui.number("moment", { min: 0 }),
    ];
  },
};
