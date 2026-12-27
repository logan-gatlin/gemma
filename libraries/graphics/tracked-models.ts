import { readFileSync } from "node:fs";
import { turn, type Report, type Source } from "./onnx-files.ts";
import { Net, install, missing, start } from "./onnx-runtime.ts";
import { convert, unzip } from "./onnx-tflite.ts";

export async function open(file: Source, report: Report) {
  if (missing([file]).length) {
    const release = await turn(() => report("Waiting its turn"));
    try {
      await install([file], report);
    } finally {
      release();
    }
  }
  report("Starting");
  start();
  const nets: { readonly [name: string]: Net } = {};
  for (const [name, bytes] of Object.entries(unzip(new Uint8Array(readFileSync(file.file))))) if (name.endsWith(".tflite"))
    Object.defineProperty(nets, name.slice(0, name.lastIndexOf(".")), { get: () => new Net(convert(bytes)) });
  return nets;
}
