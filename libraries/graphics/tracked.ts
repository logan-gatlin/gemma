import type { Picture } from "@gemma/core";
import { missing, parts, type Net } from "./onnx-runtime.ts";
import { follow, nothing, visible, type State, type Steps } from "./tracked-follow.ts";
import type { About, Progress } from "./model-card.ts";
import type { Part, Report, Source } from "./onnx-files.ts";

export interface Model extends About {
  readonly name: string; failed?: unknown;
  missing(): readonly Part[]; parts(): readonly Part[]; open(report: Report): Promise<Steps>;
}
export interface Tracking {
  readonly inputs: { readonly image: Picture | null; readonly count: number | null }; readonly again: boolean; readonly exporting: boolean;
  readonly previous: { readonly inputs: { readonly image: Picture | null }; readonly state: State | null } | null;
  changed(input: "image" | "count"): boolean; againIn(seconds: number): void; saveState(state: State): void; report(progress: Progress | null): void;
}
const { max, round } = Math;

export function modelOf({ file, steps, ...about }: About & { readonly name: string; readonly file: Source; steps(nets: { readonly [name: string]: Net }): Promise<Steps> }): Model {
  let ready: Steps | undefined;
  return {
    ...about, missing: () => missing([file]), parts: () => parts([file]),
    async open(report) {
      if (ready) return ready;
      const { open } = await import("./tracked-models.ts");
      return ready = await steps(await open(file, report));
    },
  };
}

async function fetched({ again, report }: Pick<Tracking, "again" | "report">, model: Model) {
  if (!again) {
    report(null);
    if (model.failed) throw model.failed;
    return false;
  }
  model.failed = undefined;
  report({ stage: "Starting" });
  try {
    return !!await model.open((stage, done, total) => report({ stage, ...total && { done, total } }));
  } catch (error) {
    throw model.failed = error;
  }
}

export async function tracked(context: Tracking, model: Model) {
  const { inputs: { image, count }, changed, previous, exporting, againIn, saveState, report } = context, without = model.missing().length > 0;
  if (without && exporting) throw `${model.name} has to download its model first. Press Download on its card.`;
  if (without && !await fetched(context, model)) return null;
  const steps = await model.open(() => {}), { look } = await import("./tracked-look.ts");
  if (!image || count === null) return report(null), null;
  const at = performance.now() / 1000, { width, height } = image.texture, fresh = !previous?.state || changed("image") || changed("count");
  const last = previous?.inputs.image?.texture, known = last?.width === width && last.height === height ? previous?.state : null;
  const state = follow(known ?? nothing, { view: look(image), fresh, now: at, most: max(0, round(count)), thorough: exporting }, steps);
  if (state.open) againIn(0.1);
  saveState(state);
  return visible(state, at);
}
