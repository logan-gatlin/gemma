import { readFileSync } from "node:fs";
import type { Report, Source } from "./onnx-files.ts";
import { Net, obtain, start } from "./onnx-runtime.ts";
import { convert, unzip } from "./onnx-tflite.ts";

export async function open(file: Source, report: Report) {
  await obtain([file], report);
  report("Starting");
  start();
  const nets: { readonly [name: string]: Net } = {};
  for (const [name, bytes] of Object.entries(unzip(new Uint8Array(readFileSync(file.file))))) if (name.endsWith(".tflite"))
    Object.defineProperty(nets, name.slice(0, name.lastIndexOf(".")), { get: () => new Net(convert(bytes)) });
  return nets;
}
