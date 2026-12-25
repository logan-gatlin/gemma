import { endings, input, number, output, string, ui, vector } from "@gemma/core";

export default {
  name: "Film Facts",
  description: "How long a film is, and how large",
  accent: "#6db8ff",
  inputs: { file: input(string(), "", "The path of the film.") },
  outputs: {
    seconds: output(number(), "How long the film is."),
    size: output(vector(2), "Its width and height in pixels."),
  },
  execute({ inputs: { file }, openFilm }) {
    if (!file) return null;
    const film = openFilm(file);
    if (!film) return null;
    return { seconds: film.seconds, size: [film.width, film.height] };
  },
  display({ output }) {
    const film = { filters: [["Films", endings.Films]] }, size = output("size");
    return [
      ui.textLine("file", { press: ui.file("file", film) }),
      ui.ports(ui.readout(output("seconds") ?? "—", { unit: "s" }), { output: "seconds" }),
      ui.ports(ui.readout(size ? size.join(" × ") : "—"), { output: "size" }),
    ];
  },
};
