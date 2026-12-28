import { readFileSync } from "node:fs";
import node, { face, inputs, ports } from "../../libraries/graphics/hugging-face.ts";
import type { Given, Seen } from "../../libraries/graphics/hub-run.ts";
import type { Revision } from "../../libraries/graphics/hub.ts";

const setup = new URL("../../libraries/graphics/variants/hugging-face/Name a Picture/setup.json", import.meta.url);
const pin: Revision = JSON.parse(readFileSync(setup, "utf8")).nodes.model.settings.revision;
const detector: Revision = JSON.parse(readFileSync(new URL("../Find Objects/setup.json", setup), "utf8")).nodes.model.settings.revision;
const matcher: Revision = JSON.parse(readFileSync(new URL("../Match Words/setup.json", setup), "utf8")).nodes.model.settings.revision;
const chosen = (state: string) => state === "boxes" ? detector : state === "words" ? matcher : pin;

export default {
  ...node,
  inputs: ({ model }: Given) => inputs(chosen(model).task),
  outputs: ({ model }: Given) => ports(model && !["unknown", "ready"].includes(model) ? chosen(model).task : undefined),
  async execute({ model, image }: Given) {
    if (model === "boxes") return { picture: image, names: ["clock"], scores: [0.95723], positions: [[-0.059, 3.21]], widths: [51.26], heights: [51.99] };
    if (model === "words") return { names: ["cat", "person", "blue sky"], scores: [0.027835, 0.907382, 0.064784] };
    if (model === "unknown") return { offer: { issue: "No public model found under this name.", retry: true } };
    if (model === "ready") return { offer: { pin } };
    if (model === "downloading") return { progress: { stage: "Downloading", done: 8, total: 15 } };
    if (model === "failed") return { offer: { issue: "The download stopped. Check your connection.", retry: true } };
    return { names: ["mask", "electric fan", "sea urchin", "lampshade", "iPod"], scores: [0.08285, 0.04749, 0.04580, 0.03596, 0.02828] };
  },
  display({ model: state, image, words }: Given, last: Seen) {
    const pin = chosen(state), model = state === "unknown" ? "example/missing-model" : pin.name, revision = !state || ["unknown", "ready"].includes(state) ? null : pin;
    return face({ model, image, revision, words }, { ...last, model, revision }, files => ["running", "boxes", "words"].includes(state) ? [] : [...files]);
  },
};
