import type { Picture } from "@gemma/core";
import { again, againIn, exporting } from "@gemma/core/internal.ts";
import { missing, parts, type Net } from "./onnx-runtime.ts";
import { follow, nothing, visible, type State, type Steps } from "./tracked-follow.ts";
import { told, type About } from "./model-card.ts";
import type { Part, Report, Source } from "./onnx-files.ts";

export interface Model extends About {
  readonly name: string; failed?: unknown;
  missing(): readonly Part[]; parts(): readonly Part[]; open(report: Report): Promise<Steps>;
}
export interface Tracking { readonly image: Picture | null; readonly count: number | null }
export interface Followed extends Partial<Tracking> { readonly state?: State }
const { floor, max } = Math;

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

async function fetched(model: Model) {
  if (!again()) {
    told(null);
    if (model.failed) throw model.failed;
    return false;
  }
  model.failed = undefined;
  told({ stage: "Starting" });
  try {
    return !!await model.open((stage, done, total) => told({ stage, ...total && { done, total } }));
  } catch (error) {
    throw model.failed = error;
  }
}

export async function tracked({ image, count }: Tracking, last: Followed, model: Model) {
  const without = model.missing().length > 0, thorough = exporting();
  if (without && thorough) throw `${model.name} has to download its model first. Press Download on its card.`;
  if (without && !await fetched(model)) return null;
  const steps = await model.open(() => {}), { look } = await import("./tracked-look.ts");
  told(null);
  if (!image || count === null) return null;
  const at = performance.now() / 1000, { width, height } = image.texture, fresh = !last.state || image !== last.image || count !== last.count;
  const known = last.image?.texture.width === width && last.image.texture.height === height ? last.state : null;
  const state = follow(known ?? nothing, { view: look(image), fresh, now: at, most: max(0, floor(count)), thorough }, steps);
  if (state.open) againIn(0.1);
  return { state, seen: visible(state, at) };
}
