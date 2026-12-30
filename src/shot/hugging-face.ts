import { readFileSync } from "node:fs";
import { all } from "@gemma/core";
import HuggingFace, { face, type Row } from "../../libraries/graphics/hugging-face.ts";
import type { Given, Seen } from "../../libraries/graphics/hub-run.ts";
import type { Revision } from "../../libraries/graphics/hub.ts";

function variant(name: string): Revision {
  const setup = new URL(`../../libraries/graphics/variants/hugging-face/${name}/setup.json`, import.meta.url);
  return JSON.parse(readFileSync(setup, "utf8")).nodes.model.values.revision;
}
const pin = variant("Name a Picture");
const variants: Record<string, Revision> = { boxes: variant("Find Objects"), words: variant("Match Words"), speech: variant("Speech to Text"), sound: variant("Name a Sound") };
const chosen = (state: string) => variants[state.replace("-ready", "")] ?? pin;
const ready = (state: string) => state === "ready";

export default class extends HuggingFace {
  protected selected() {
    const { model } = this;
    return !model || model === "unknown" || ready(model) ? null : chosen(model);
  }

  async infer({ model, image }: Given): Promise<Seen> {
    if (model === "boxes") return { picture: image, names: ["clock"], scores: [0.95723], positions: [[-0.059, 3.21]], widths: [51.26], heights: [51.99] };
    if (model === "words") return { names: ["cat", "person", "blue sky"], scores: [0.027835, 0.907382, 0.064784] };
    if (model === "unknown") return { offer: { issue: "No public model found under this name.", retry: true } };
    if (ready(model)) return { offer: { pin } };
    if (model.endsWith("-ready")) return {};
    if (model === "speech") return { text: "Hello, welcome to the show.", pieces: ["Hello,", "welcome", "to", "the", "show."], starts: [0.2, 0.96, 1.36, 1.66, 1.84], ends: [0.96, 1.36, 1.66, 1.84, 2.1], status: "Quiet" };
    if (model === "sound") return { names: ["Speech", "Speech synthesizer", "Sound effect", "Male speech, man speaking", "Narration, monologue"], scores: [0.68560, 0.37708, 0.07951, 0.06883, 0.06286], status: "Listening" };
    if (model === "downloading") return { progress: { stage: "Downloading", done: 8, total: 15 } };
    if (model === "failed") return { offer: { issue: "The download stopped. Check your connection.", retry: true } };
    return { names: ["mask", "electric fan", "sea urchin", "lampshade", "iPod"], scores: [0.08285, 0.04749, 0.04580, 0.03596, 0.02828] };
  }

  display({ image, words }: Row) {
    const state = this.model, last = this.history[all<HuggingFace>().index];
    const model = state === "unknown" ? "example/missing-model" : chosen(state).name, revision = this.selected();
    const sound = state === "sound" || state === "speech" ? { rate: 16000, samples: new Float32Array() } : null;
    return face({ model, image, revision, words, sound }, { ...last, model, revision }, files => state === "running" || variants[state] ? [] : [...files]);
  }
}
