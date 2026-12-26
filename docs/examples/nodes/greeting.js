import { choice, input, output, string, ui, setting, boolean } from "@gemma/core";

const words = {
  English: "Good morning",
  French: "Bonjour",
  Spanish: "Buenos días",
  Turkish: "Günaydın",
};

export default {
  name: "Greeting",
  description: "Say good morning in one of four languages",
  accent: "#ffcf6b",
  settings: {
    language: setting(choice(...Object.keys(words)), "English"),
    loud: setting(boolean({ names: ["Quiet", "Loud"] }), false),
  },
  inputs: { name: input(string(), "Ada", "Who is greeted.") },
  outputs: { text: output(string(), "The greeting.") },
  execute({ inputs: { name }, config: { language, loud } }) {
    if (name === null) return null;
    const text = `${words[language]}, ${name}!`;
    return { text: loud ? text.toUpperCase() : text };
  },
  display: () => [
    ui.readout({ output: "text" }),
    ui.textLine("name", { hint: "Whose name?" }),
    ui.select("language"),
    ui.select("loud"),
  ],
};
