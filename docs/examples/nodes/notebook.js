import { input, instruments, output, string, ui, setting, boolean } from "@gemma/core";
import { saver } from "@gemma/core/internal.ts";

export default {
  name: "Notebook",
  description: "Write a text into a file with one click",
  accent: "#9bd3a6",
  saves: true,
  settings: { pressed: setting(boolean(), false) },
  inputs: {
    text: input(string(), "Water the plants.", "What to write."),
    file: input(string(), "note.txt", "The path of the file."),
  },
  outputs: { saved: output(string(), "The path of the file, once it is written.") },
  execute({ text, file, pressed }) {
    if (saver().turned("key", pressed) && text !== null && file) {
      saver().start(file);
      saver().text(text);
      saver().finish();
    }
    return { saved: saver().saved };
  },
  display({ outputs }) {
    return [
      ui.textLine("text"),
      ui.textLine("file"),
      instruments.springKeys([[ui.hold("pressed"), "Write"]]),
      ui.ports(ui.readout(outputs.saved?.split("/").at(-1) ?? "—"), { output: "saved" }),
    ];
  },
};
