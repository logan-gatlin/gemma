import { now } from "@gemma/core";
import { missing, paths } from "./onnx-runtime.js";
import { follow, nothing, visible } from "./tracked-follow.js";

const { max, round } = Math;

export function modelOf({ file, steps, ...about }) {
  let ready;
  return {
    ...about, missing: () => missing([file]), paths: () => paths([file]),
    async open(report) {
      if (ready) return ready;
      const { open } = await import("./tracked-models.js");
      return ready = await steps(await open(file, report));
    },
  };
}

async function fetched({ again, report }, model) {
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

export async function tracked(context, model) {
  const { inputs: { image, count }, changed, previous, exporting, againIn, saveState, report } = context, without = model.missing().length > 0;
  if (without && exporting) throw `${model.name} has to download its model first. Press Download on its card.`;
  if (without && !await fetched(context, model)) return null;
  const steps = await model.open(() => {}), { look } = await import("./tracked-look.js");
  if (!image || count === null) return report(null), null;
  const at = now(), { width, height } = image.texture, fresh = !previous?.state || changed("image") || changed("count");
  const last = previous?.inputs.image?.texture, known = last?.width === width && last.height === height ? previous.state : null;
  const state = follow(known ?? nothing, { view: look(image), fresh, now: at, most: max(0, round(count)), thorough: exporting }, steps);
  if (state.open) againIn(0.1);
  saveState(state);
  return visible(state, at);
}
