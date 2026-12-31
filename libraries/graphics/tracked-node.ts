import { type Numbers, type Picture, type Step, type Table, type Vector2 } from "@gemma/core";
import { field, plate } from "@gemma/ui";
import { nodeError, reported } from "@gemma/core/internal.ts";
import { board, glass, picture, strip, type Doll, type Figure, type Joints } from "./tracked-card.ts";
import { tracked, type Model, type Followed, type Tracking } from "./tracked.ts";
import type { Visible } from "./tracked-follow.ts";
import { work, type Progress } from "./model-card.ts";

interface Tracker<More> {
  readonly name: string; readonly description: string; readonly tags: readonly string[]; readonly icon: string;
  readonly count: number; readonly picks: readonly string[]; readonly pick?: string;
  readonly jacks: Table<number>; readonly height: number; readonly chains: readonly Numbers[];
  readonly foresee?: () => void;
  find(seen: Visible<More>, image: Picture): Table<unknown>;
  place(pick: string, seen: Visible<More>, image: Picture): Vector2 | Joints | undefined;
  details?(result: Table<unknown>, tracked: readonly (More | null)[]): Table<unknown>;
  figures(result: Table<unknown>, picked: readonly string[]): readonly Figure[];
  dolls(result: Table<unknown>): readonly Doll[];
}

export const tracker = <Row extends Tracking, Result extends Table<unknown>, More = object>(model: Model<More>, { name, description, tags, icon, count: usual, picks: choices, pick = "joint", jacks, height, chains, foresee, find, place, details, figures, dolls }: Tracker<More>) => class TrackerNode {
  static meta = { name, description, tags, icon, accent: "#ffd166" };
  picks: readonly string[] = [];
  count: Step<1> = usual;
  readonly memory: { history?: Followed<More> } = {};

  async execute(row: Row): Promise<Result | undefined> {
    const { picks } = this;
    for (const name of picks) if (!choices.includes(name)) throw `Unknown ${pick} “${name}”`;
    if (new Set(picks).size < picks.length) throw `Every ${pick} is picked once`;
    const found = await tracked(row, this.memory.history, model);
    foresee?.();
    if (!found) return;
    this.memory.history = found.state;
    const result = { ...find(found.seen, row.image) };
    for (const name of choices) result[name] = place(name, found.seen, row.image);
    return result as Result;
  }

  display(given: Partial<Row>, made?: Result) {
    return this.card(given, model, made);
  }

  card({ image }: Partial<Row>, source: Model<More>, made?: Result) {
    const row: Table<unknown> = made ?? {}, picked = this.picks;
    const result = details ? details(row, this.memory.history?.all ?? []) : row;
    const files = source.missing(), status = { error: nodeError(), progress: reported().progress as Progress | null };
    const view = files.length ? work(glass.width, glass.height, source, files, status) : picture(status.error ? undefined : image, figures(result, picked), chains);
    const face = plate(
      Object.entries(jacks).reduce((view, [output, at]) => view.ports({ output, at }), view.ports({ input: "image" })),
      board(height, dolls(result), chains, picked), field("count", { min: 1, max: 20 }),
      ...picked.map(name => strip(name, row[name] as Vector2 | Joints | undefined, picked)),
    );
    for (const name of choices) if (!picked.includes(name)) face.hide(name);
    return face;
  }
};
