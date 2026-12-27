import { points, vector, type Numbers, type Picture, type Size, type Vector2, type Vector3 } from "@gemma/core";
import { again, exporting } from "@gemma/core/internal.ts";
import { missing, parts, type Net } from "./onnx-runtime.ts";
import { follow, nothing, settled, visible, type State, type Steps } from "./tracked-follow.ts";
import { fromRecord } from "./pass.ts";
import { told, type About } from "./model-card.ts";
import type { Part, Report, Source } from "./onnx-files.ts";

export interface Model<More = object> extends About {
  readonly name: string; failed?: unknown;
  missing(): readonly Part[]; parts(): readonly Part[]; open(report: Report): Promise<Steps<More>>;
}
export interface Tracking { readonly image: Picture | null; readonly count: number | null }
export interface Followed<More = object> { readonly state?: State<More> & Size & { readonly mark: number; readonly count: number } }
const { floor, max } = Math;

export const joint = { position: vector(3) };
export const flat = ([x, y]: Numbers, { width, height }: Size): Vector2 => [x - width / 2, height / 2 - y];
export const placed = (places: readonly Vector3[], size: Size) => fromRecord(points(joint), { length: places.length, position: places.flatMap(place => [...flat(place, size), place[2]]) });

export function modelOf<More>({ file, steps, ...about }: About & { readonly name: string; readonly file: Source; steps(nets: { readonly [name: string]: Net }): Promise<Steps<More>> }): Model<More> {
  let ready: Steps<More> | undefined;
  return {
    ...about, missing: () => missing([file]), parts: () => parts([file]),
    async open(report) {
      if (ready) return ready;
      const { open } = await import("./tracked-models.ts");
      return ready = await steps(await open(file, report));
    },
  };
}

async function fetched<More>(model: Model<More>) {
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

export async function tracked<More>({ image, count }: Tracking, last: Followed<More>, model: Model<More>) {
  const without = model.missing().length > 0, thorough = exporting();
  if (without && thorough) throw `${model.name} has to download its model first. Press Download on its card.`;
  if (without && !await fetched(model)) return null;
  const steps = await model.open(() => {}), { look } = await import("./tracked-look.ts");
  told(null);
  if (!image || count === null) return null;
  const { width, height } = image, view = look(image), { mark } = view, known = last.state?.width === width && last.state.height === height ? last.state : null;
  const fresh = mark !== known?.mark || count !== known.count;
  if (!fresh && settled(known)) return { state: known, seen: visible(known, 0) };
  const at = performance.now() / 1000, all = follow(known ?? nothing, { view: () => view, fresh, now: at, most: max(0, floor(count)), thorough }, steps);
  return { state: { ...all, width, height, mark, count }, seen: visible(all, at) };
}
