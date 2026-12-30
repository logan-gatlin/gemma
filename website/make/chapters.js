import { plain, written } from "./cut.js";
import { at } from "./kinds.js";

const set = (word, bevel) => ({ bevel, letters: written(word, 10, 0, { font: "besley", weight: 900, slack: 0.004, bevel }).letters.map(plain) });
await Bun.write(`${process.argv[2] ?? at("website/site/art")}/chapters.json`, JSON.stringify({ node: set("Node", 0.2), values: set("Values", 0.12), face: set("Face", 0.12), project: set("Project", 0.2), book: set("Nodenomicon", 0.12) }));
