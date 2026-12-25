import { endings, input, instruments, number, output, string, texture, ui } from "@gemma/core";

export default {
  name: "Film Still",
  description: "One picture out of a film",
  accent: "#6db8ff",
  inputs: {
    file: input(string(), "", "The path of the film."),
    moment: input(number(), 1, "Which moment to show, in seconds."),
  },
  outputs: { image: output(texture(), "The picture at this moment.") },
  execute({ inputs: { file, moment }, openFilm }) {
    if (!file || moment === null) return null;
    const film = openFilm(file);
    return { image: film && film.show(moment) };
  },
  display({ output }) {
    const film = { filters: [["Films", endings.Films]] };
    return [
      ui.ports(instruments.picturePanel(output("image")), { output: "image" }),
      ui.textLine("file", { press: ui.file("file", film) }),
      ui.number("moment", { min: 0, unit: "s" }),
    ];
  },
};
