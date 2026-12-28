import { attend } from "./onnx-job.ts";
import type { Order } from "./depth.ts";
import type { see } from "./depth-model.ts";

attend(async ({ module, gpu, ...picture }: Order) => {
  const eye: { readonly see: typeof see } = await import(module);
  return eye.see(picture, gpu);
});
