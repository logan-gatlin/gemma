import { choice, input, output, string, ui } from "@gemma/core";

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
  inputs: { name: input(string(), "Ada", "Who is greeted.") },
  config: { language: "English", loud: false },
  validate: { language: choice(...Object.keys(words)) },
  outputs: { text: output(string(), "The greeting.") },
  execute({ inputs: { name }, config: { language, loud } }) {
    if (name === null) return null;
    const text = `${words[language]}, ${name}!`;
    return { text: loud ? text.toUpperCase() : text };
  },
  display: [
    ui.readout({ output: "text" }),
    ui.textLine("name", { hint: "Whose name?" }),
    ui.select("language", { options: Object.keys(words) }),
    ui.select("loud", { labels: ["Quiet", "Loud"] }),
  ],
};
