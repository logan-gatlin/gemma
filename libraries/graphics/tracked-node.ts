import { dense, array, choice, input, number, output, setting, texture, vector, type Box, type Numbers, type Output, type Picture, type Remembered, type Table, type Vector2 } from "@gemma/core";
import { field, plate } from "@gemma/ui";
import { node } from "@gemma/core/internal.ts";
import { board, glass, picture, strip, type Doll, type Figure, type Joints } from "./tracked-card.ts";
import { tracked, type Model, type Tracking } from "./tracked.ts";
import type { Visible } from "./tracked-follow.ts";
import { work } from "./model-card.ts";

interface Tracker<More> {
  readonly name: string; readonly description: string; readonly tags: readonly string[]; readonly icon: string;
  readonly image: string; readonly count: readonly [usual: number, about: string]; readonly picks: readonly string[]; readonly pick?: string;
  readonly outputs: Table<Output>; readonly jacks: Table<number>; readonly height: number; readonly chains: readonly Numbers[];
  readonly kindOf?: (pick: string) => Output | undefined; readonly foresee?: () => void;
  find(seen: Visible<More>, image: Picture): Table<unknown>;
  place(pick: string, seen: Visible<More>, image: Picture): Vector2 | Joints | null;
  figures(last: Remembered, picked: readonly string[]): readonly Figure[];
  dolls(last: Remembered): readonly Doll[];
}

interface Given extends Tracking { readonly picks: readonly (string | null)[] }
export interface Run { execute(given: Given, last: Remembered): Promise<Table<unknown> | null>; display(given: Given, last: Remembered): Box }

export const tracker = <More>(model: Model<More>, { name, description, tags, icon, image: whole, count: [usual, about], picks: all, pick = "joint", outputs, jacks, height, chains, kindOf, foresee, find, place, figures, dolls }: Tracker<More>) => node({
  name, description, tags, icon, accent: "#ffd166",
  downloads: model.parts,
  settings: {
    picks: setting(array(choice(...all)), [], "", { check(list) { if (new Set(list).size < list.length) throw `Every ${pick} is picked once`; } }),
  },
  inputs: { image: input(texture(), null, whole), count: input(number({ step: 1 }), usual, about) },
  outputs: ({ picks }): Table<Output> => ({
    ...outputs, ...Object.fromEntries(picks.map(name => [name, kindOf?.(name) ?? output(vector(2), `Where this ${pick} is in the picture.`, { label: name })])),
  }),
  async execute(given, last: Remembered) {
    const { image } = given, picks = dense(given.picks), found = await tracked(given, last, model);
    foresee?.();
    if (!found || !image) return null;
    const { state, seen } = found;
    return { state, ...find(seen, image), ...Object.fromEntries(picks.map(name => [name, place(name, seen, image)])) };
  },
  display({ image, picks }, last: Remembered) {
    const files = model.missing(), picked = dense(picks), view = files.length ? work(glass.width, glass.height, model, files, last) : picture(last.error ? null : image, figures(last, picked), chains);
    return plate(
      Object.entries(jacks).reduce((view, [output, at]) => view.ports({ output, at }), view.ports({ input: "image" })),
      board(height, dolls(last), chains, picked), field("count", { min: 1, max: 20 }),
      ...picked.map(name => strip(name, last[name], picked)),
    );
  },
}) as Run;
