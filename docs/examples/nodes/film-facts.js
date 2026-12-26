import { input, number, output, string, ui, vector } from "@gemma/core";
import { openFilm } from "@gemma/core/internal.ts";

export default {
  name: "Film Facts",
  description: "How long a film is, and how large",
  accent: "#6db8ff",
  inputs: { file: input(string(), "", "The path of the film.") },
  outputs: {
    seconds: output(number(), "How long the film is."),
    size: output(vector(2), "Its width and height in pixels."),
  },
  execute({ file }) {
    if (!file) return null;
    const film = openFilm(file);
    if (!film) return null;
    return { seconds: film.seconds, size: [film.width, film.height] };
  },
  display({ outputs }) {
    const film = { filters: [["Films", ["mp4", "mov", "webm"]]] }, size = outputs.size;
    return [
      ui.textLine("file", { press: ui.file("file", film) }),
      ui.ports(ui.readout(outputs.seconds ?? "—", { unit: "s" }), { output: "seconds" }),
      ui.ports(ui.readout(size ? size.join(" × ") : "—"), { output: "size" }),
    ];
  },
};
