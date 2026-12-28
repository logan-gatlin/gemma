import { folder } from "./onnx-files.ts";
import { open, portable, start, tensor, type Session } from "./onnx-runtime.ts";
import type { Image } from "./matte-pixels.ts";

export const file = {
  resume: true, url: "https://huggingface.co/onnx-community/depth-anything-v2-small/resolve/4472b7362082ad9968fee890ca0f1e5aca36b93d/onnx/model_fp16.onnx",
  size: 49642442, sha256: "2df6223f206b5164e21f664ace61dabeb9bb6a49b8b5a3e00510b4807d0f5b04", file: folder("models", "depth-anything-v2-small-4472b73.onnx"),
};
const mean = [0.485, 0.456, 0.406], spread = [0.229, 0.224, 0.225];
const slow = 250, took: { gpu?: number; cpu?: number } = {};
let known: { readonly session: Session; readonly gpu: boolean; warm?: boolean } | undefined;

export async function see({ width, height, data }: Image, wish: boolean) {
  const { gpu: card = 0, cpu = 0 } = took, gpu = wish && !portable && !(card > slow && cpu < card), area = width * height, values = new Float32Array(3 * area);
  if (known?.gpu !== gpu) {
    known?.session.dispose();
    known = undefined;
    start();
    known = { session: open(file.file, gpu), gpu };
  }
  for (let i = 0; i < area; i++) for (let c = 0; c < 3; c++) values[c * area + i] = (data[4 * i + c] / 255 - mean[c]) / spread[c];
  const since = performance.now(), { predicted_depth: { data: found } } = known.session.run({ pixel_values: tensor(values, 1, 3, height, width) }, { predicted_depth: null }, {});
  if (known.warm) took[gpu ? "gpu" : "cpu"] ??= performance.now() - since;
  known.warm = true;
  if (!(found instanceof Float32Array) || found.length !== area || !found.every(Number.isFinite)) throw Error("The model gave no distances");
  return found;
}
