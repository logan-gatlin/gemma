import { attend } from "./onnx-job.ts";
import type { Order } from "./depth.ts";
import type { see } from "./depth-model.ts";

const idle = setTimeout(() => process.exit(), 60_000);

attend(async ({ module, gpu, ...picture }: Order) => {
  idle.refresh();
  const eye: { readonly see: typeof see } = await import(module), found = await eye.see(picture, gpu);
  idle.refresh();
  return found;
});
